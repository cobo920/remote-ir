use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::profile::{
    BitOrder, ChecksumSpec, ConstraintSpec, EncodingSpec, FieldSpec, FieldTransform, MessageSource,
    OperationSpec, ProfileBundle, StateModelSpec,
};
use crate::value::{InputValue, ValueMap};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimingPulse {
    pub mark_us: u32,
    pub space_us: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimingSignal {
    pub frequency_hz: u32,
    pub pulses: Vec<TimingPulse>,
}

impl TimingSignal {
    pub fn duration_us(&self) -> u64 {
        self.pulses.iter().fold(0_u64, |duration, pulse| {
            duration + u64::from(pulse.mark_us) + u64::from(pulse.space_us)
        })
    }

    pub fn to_document(&self) -> TimingDocument {
        TimingDocument {
            format: "bto-ir-timings".into(),
            version: 1,
            frequency_hz: self.frequency_hz,
            pulses_us: self
                .pulses
                .iter()
                .map(|pulse| [pulse.mark_us, pulse.space_us])
                .collect(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct TimingDocument {
    pub format: String,
    pub version: u32,
    pub frequency_hz: u32,
    pub pulses_us: Vec<[u32; 2]>,
}

impl TimingDocument {
    fn into_signal(self) -> Result<TimingSignal> {
        if self.format != "bto-ir-timings" || self.version != 1 {
            return Err(Error::InvalidProfile(format!(
                "固定タイミングはformat `bto-ir-timings`、version 1にしてください（実際: `{}` version {}）",
                self.format, self.version
            )));
        }
        if !(25_000..=50_000).contains(&self.frequency_hz) {
            return Err(Error::InvalidProfile(format!(
                "固定タイミングのfrequency_hz {}は25,000〜50,000の範囲外です",
                self.frequency_hz
            )));
        }
        if self.pulses_us.is_empty() || self.pulses_us.len() > 2_400 {
            return Err(Error::InvalidProfile(format!(
                "固定タイミングのパルス数{}は1〜2,400にしてください",
                self.pulses_us.len()
            )));
        }
        let pulses = self
            .pulses_us
            .into_iter()
            .enumerate()
            .map(|(index, [mark_us, space_us])| {
                if mark_us == 0 && space_us == 0 {
                    return Err(Error::InvalidProfile(format!(
                        "固定タイミングのパルス{index}はMARKとSPACEを両方0にできません"
                    )));
                }
                Ok(TimingPulse { mark_us, space_us })
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(TimingSignal {
            frequency_hz: self.frequency_hz,
            pulses,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Emission {
    pub signal: TimingSignal,
    pub delay_after_us: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransmissionPlan {
    pub emissions: Vec<Emission>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Adjustment {
    pub parameter: String,
    pub previous: InputValue,
    pub current: InputValue,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderResult {
    pub operation_id: String,
    pub resolved_values: ValueMap,
    pub frame: Option<Vec<u8>>,
    pub plan: TransmissionPlan,
    pub adjustments: Vec<Adjustment>,
}

impl RenderResult {
    pub fn only_signal(&self) -> Result<&TimingSignal> {
        if self.plan.emissions.len() != 1 {
            return Err(Error::InvalidState(format!(
                "この出力形式ではemissionを1つだけ扱えます（実際: {}）",
                self.plan.emissions.len()
            )));
        }
        Ok(&self.plan.emissions[0].signal)
    }
}

pub fn render_operation(
    bundle: &ProfileBundle,
    operation_id: &str,
    supplied_values: &ValueMap,
) -> Result<RenderResult> {
    let operation = bundle
        .operation(operation_id)
        .ok_or_else(|| Error::UnknownOperation(operation_id.into()))?;

    if operation.requires_state() || !supplied_values.is_empty() {
        bundle.validate_values(supplied_values)?;
    }

    let (resolved_values, adjustments) =
        if operation.requires_state() || !supplied_values.is_empty() {
            resolve_constraints(bundle, supplied_values)?
        } else {
            (ValueMap::new(), Vec::new())
        };
    if operation.requires_state() {
        bundle.validate_values(&resolved_values)?;
    }

    let message = bundle
        .message(operation.message())
        .ok_or_else(|| Error::UnknownMessage(operation.message().into()))?;
    let (frame, signal) = match &message.source {
        MessageSource::FixedTimings { path } => {
            if matches!(operation, OperationSpec::StateUpdate { .. }) {
                return Err(Error::InvalidProfile(format!(
                    "state-update操作`{operation_id}`はfixed-timingsメッセージを使用できません"
                )));
            }
            let path = bundle.resolve_asset(path)?;
            let input = std::fs::read_to_string(&path).map_err(|source| Error::Read {
                path: path.clone(),
                source,
            })?;
            let document =
                serde_json::from_str::<TimingDocument>(&input).map_err(|source| Error::Json {
                    path: path.clone(),
                    source,
                })?;
            (None, document.into_signal()?)
        }
        MessageSource::EncodedData { data } => {
            if matches!(operation, OperationSpec::StateUpdate { .. }) {
                return Err(Error::InvalidProfile(format!(
                    "state-update操作`{operation_id}`はencoded-dataメッセージを使用できません"
                )));
            }
            let encoding_id = message.encoding.as_deref().ok_or_else(|| {
                Error::InvalidProfile(format!(
                    "符号化データメッセージ`{}`にencodingがありません",
                    message.id
                ))
            })?;
            let encoding = bundle
                .encoding(encoding_id)
                .ok_or_else(|| Error::UnknownEncoding(encoding_id.into()))?;
            (Some(data.clone()), encode_frame(encoding, data)?)
        }
        MessageSource::StateFrame { model } => {
            if !matches!(operation, OperationSpec::StateUpdate { .. }) {
                return Err(Error::InvalidProfile(format!(
                    "command操作`{operation_id}`はstate-frameメッセージを使用できません"
                )));
            }
            let state_model = bundle
                .state_model(model)
                .ok_or_else(|| Error::UnknownStateModel(model.clone()))?;
            let encoding_id = message.encoding.as_deref().ok_or_else(|| {
                Error::InvalidProfile(format!(
                    "state-frameメッセージ`{}`にencodingがありません",
                    message.id
                ))
            })?;
            let encoding = bundle
                .encoding(encoding_id)
                .ok_or_else(|| Error::UnknownEncoding(encoding_id.into()))?;
            let frame = generate_state_frame(bundle, state_model, &resolved_values)?;
            let signal = encode_frame(encoding, &frame)?;
            (Some(frame), signal)
        }
    };

    Ok(RenderResult {
        operation_id: operation_id.into(),
        resolved_values,
        frame,
        plan: TransmissionPlan {
            emissions: vec![Emission {
                signal,
                delay_after_us: 0,
            }],
        },
        adjustments,
    })
}

fn resolve_constraints(
    bundle: &ProfileBundle,
    supplied_values: &ValueMap,
) -> Result<(ValueMap, Vec<Adjustment>)> {
    let mut values = supplied_values.clone();
    let mut adjustments = Vec::new();

    for _ in 0..=bundle.profile().constraints.len() {
        let mut changed = false;
        for constraint in &bundle.profile().constraints {
            let ConstraintSpec::Implies {
                if_parameter,
                if_value,
                then_parameter,
                then_value,
                message,
            } = constraint
            else {
                continue;
            };
            if values.get(if_parameter) != Some(if_value) {
                continue;
            }
            let Some(previous) = values.get(then_parameter).cloned() else {
                continue;
            };
            if previous == *then_value {
                continue;
            }
            values.insert(then_parameter.clone(), then_value.clone());
            adjustments.push(Adjustment {
                parameter: then_parameter.clone(),
                previous,
                current: then_value.clone(),
                reason: message
                    .clone()
                    .unwrap_or_else(|| format!("`{if_parameter} = {if_value}`の副作用")),
            });
            changed = true;
        }
        if !changed {
            break;
        }
    }

    bundle.validate_values(&values)?;
    for constraint in &bundle.profile().constraints {
        let ConstraintSpec::AllowedWhen {
            parameter,
            value,
            when_parameter,
            when_values,
            message,
        } = constraint
        else {
            continue;
        };
        if values.get(parameter) == Some(value)
            && values
                .get(when_parameter)
                .is_none_or(|actual| !when_values.contains(actual))
        {
            return Err(Error::InvalidState(message.clone().unwrap_or_else(|| {
                format!("`{parameter} = {value}`は現在の`{when_parameter}`では使用できません")
            })));
        }
    }
    Ok((values, adjustments))
}

fn generate_state_frame(
    bundle: &ProfileBundle,
    model: &StateModelSpec,
    values: &ValueMap,
) -> Result<Vec<u8>> {
    let selector = values.get(&model.template_selector).ok_or_else(|| {
        Error::InvalidState(format!(
            "テンプレート選択パラメーター`{}`がありません",
            model.template_selector
        ))
    })?;
    let selector = match selector {
        InputValue::String(value) => value,
        _ => {
            return Err(Error::InvalidState(format!(
                "テンプレート選択パラメーター`{}`は文字列で指定してください",
                model.template_selector
            )));
        }
    };
    let template_path = model.templates.get(selector).ok_or_else(|| {
        Error::InvalidState(format!(
            "状態モデル`{}`に`{selector}`用テンプレートがありません",
            model.id
        ))
    })?;
    let mut frame = bundle.read_template(template_path, model.byte_length)?;
    for field in &model.fields {
        apply_field(&mut frame, field, values)?;
    }
    for checksum in &model.checksums {
        match checksum {
            ChecksumSpec::Sum8 {
                start,
                end_exclusive,
                output,
            } => {
                frame[*output] = frame[*start..*end_exclusive]
                    .iter()
                    .fold(0_u8, |sum, byte| sum.wrapping_add(*byte));
            }
            ChecksumSpec::TwosComplementSum8 {
                start,
                end_exclusive,
                output,
            } => {
                let sum = frame[*start..*end_exclusive]
                    .iter()
                    .fold(0_u8, |sum, byte| sum.wrapping_add(*byte));
                frame[*output] = 0_u8.wrapping_sub(sum);
            }
        }
    }
    Ok(frame)
}

fn apply_field(frame: &mut [u8], field: &FieldSpec, values: &ValueMap) -> Result<()> {
    let value = values.get(&field.parameter).ok_or_else(|| {
        Error::InvalidState(format!(
            "field用パラメーター`{}`がありません",
            field.parameter
        ))
    })?;
    let (encoded, truncate_to_mask) = if let Some(transform) = field.transform {
        match value {
            InputValue::Integer(value) => {
                let value = u64::try_from(*value).map_err(|_| {
                    Error::InvalidState(format!(
                        "パラメーター`{}`の値{value}は符号なし整数として格納できません",
                        field.parameter
                    ))
                })?;
                match transform {
                    FieldTransform::Identity => (value, false),
                    FieldTransform::UnsignedBitSlice => (value >> field.input_shift, true),
                }
            }
            _ => {
                return Err(Error::InvalidState(format!(
                    "パラメーター`{}`には整数が必要です",
                    field.parameter
                )));
            }
        }
    } else {
        let key = value.map_key();
        (
            u64::from(*field.values.get(&key).ok_or_else(|| {
                Error::InvalidState(format!(
                    "パラメーター`{}`の値`{key}`にfieldマッピングがありません",
                    field.parameter
                ))
            })?),
            false,
        )
    };
    let shifted = encoded << field.shift;
    if !truncate_to_mask && shifted & !u64::from(field.mask) != 0 {
        return Err(Error::InvalidState(format!(
            "パラメーター`{}`の値{encoded}をmask {:#04x}へ格納できません",
            field.parameter, field.mask
        )));
    }
    let shifted = u8::try_from(shifted & u64::from(field.mask))
        .expect("the shifted value was masked to an 8-bit field");
    frame[field.byte] = (frame[field.byte] & !field.mask) | (shifted & field.mask);
    Ok(())
}

fn encode_frame(encoding: &EncodingSpec, frame: &[u8]) -> Result<TimingSignal> {
    match encoding {
        EncodingSpec::PulseDistance {
            frequency_hz,
            bit_order,
            header,
            zero,
            one,
            footer_mark_us,
            sections,
            ..
        } => {
            let mut pulses = Vec::with_capacity(frame.len() * 8 + sections.len() * 2);
            for section in sections {
                pulses.push(TimingPulse {
                    mark_us: header[0],
                    space_us: header[1],
                });
                for byte in &frame[section.offset..section.offset + section.length] {
                    for bit_index in 0..8 {
                        let bit = match bit_order {
                            BitOrder::LsbFirst => bit_index,
                            BitOrder::MsbFirst => 7 - bit_index,
                        };
                        let timing = if byte & (1 << bit) == 0 { zero } else { one };
                        pulses.push(TimingPulse {
                            mark_us: timing[0],
                            space_us: timing[1],
                        });
                    }
                }
                pulses.push(TimingPulse {
                    mark_us: *footer_mark_us,
                    space_us: section.trailing_space_us,
                });
            }
            Ok(TimingSignal {
                frequency_hz: *frequency_hz,
                pulses,
            })
        }
    }
}

pub fn format_hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|byte| format!("{byte:02X}"))
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timing_document_uses_bto_ir_wire_format() {
        let signal = TimingSignal {
            frequency_hz: 36_700,
            pulses: vec![TimingPulse {
                mark_us: 1_010,
                space_us: 520,
            }],
        };
        let document = signal.to_document();
        assert_eq!(document.format, "bto-ir-timings");
        assert_eq!(document.version, 1);
        assert_eq!(document.pulses_us, vec![[1_010, 520]]);
    }
}
