use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};

use serde::Deserialize;

use crate::error::{Error, Result};
use crate::value::InputValue;

const SUPPORTED_SCHEMA_VERSION: u32 = 1;
const MIN_FREQUENCY_HZ: u32 = 25_000;
const MAX_FREQUENCY_HZ: u32 = 50_000;
const MAX_PULSES: usize = 2_400;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProfileV1 {
    pub schema_version: u32,
    pub profile_id: String,
    pub metadata: Metadata,
    pub parameters: BTreeMap<String, ParameterSpec>,
    pub operations: Vec<OperationSpec>,
    pub messages: Vec<MessageSpec>,
    #[serde(default)]
    pub encodings: Vec<EncodingSpec>,
    #[serde(default)]
    pub state_models: Vec<StateModelSpec>,
    #[serde(default)]
    pub constraints: Vec<ConstraintSpec>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Metadata {
    pub manufacturer: String,
    pub model: String,
    pub device_class: String,
    pub display_name: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", deny_unknown_fields)]
pub enum ParameterSpec {
    Boolean {
        #[serde(default)]
        required: bool,
    },
    Integer {
        minimum: i64,
        maximum: i64,
        #[serde(default)]
        unit: Option<String>,
        #[serde(default)]
        required: bool,
    },
    Enum {
        values: Vec<String>,
        #[serde(default)]
        required: bool,
    },
}

impl ParameterSpec {
    pub fn required(&self) -> bool {
        match self {
            Self::Boolean { required }
            | Self::Integer { required, .. }
            | Self::Enum { required, .. } => *required,
        }
    }

    pub fn validate_value(&self, name: &str, value: &InputValue) -> Result<()> {
        match (self, value) {
            (Self::Boolean { .. }, InputValue::Boolean(_)) => Ok(()),
            (
                Self::Integer {
                    minimum, maximum, ..
                },
                InputValue::Integer(actual),
            ) if (*minimum..=*maximum).contains(actual) => Ok(()),
            (
                Self::Integer {
                    minimum, maximum, ..
                },
                InputValue::Integer(actual),
            ) => Err(Error::InvalidState(format!(
                "`{name}`の値{actual}は{minimum}〜{maximum}の範囲外です"
            ))),
            (Self::Enum { values, .. }, InputValue::String(actual)) if values.contains(actual) => {
                Ok(())
            }
            (Self::Enum { values, .. }, InputValue::String(actual)) => {
                Err(Error::InvalidState(format!(
                    "`{name}`の値`{actual}`は未対応です（選択肢: {}）",
                    values.join(", ")
                )))
            }
            (Self::Boolean { .. }, _) => Err(Error::InvalidState(format!(
                "`{name}`はbooleanで指定してください"
            ))),
            (Self::Integer { .. }, _) => Err(Error::InvalidState(format!(
                "`{name}`は整数で指定してください"
            ))),
            (Self::Enum { .. }, _) => Err(Error::InvalidState(format!(
                "`{name}`は文字列で指定してください"
            ))),
        }
    }

    fn parse_value(&self, name: &str, raw: &str) -> Result<InputValue> {
        let value = match self {
            Self::Boolean { .. } => match raw {
                "true" => InputValue::Boolean(true),
                "false" => InputValue::Boolean(false),
                _ => {
                    return Err(Error::InvalidState(format!(
                        "`{name}`は`true`または`false`で指定してください"
                    )));
                }
            },
            Self::Integer { .. } => InputValue::Integer(raw.parse::<i64>().map_err(|_| {
                Error::InvalidState(format!("`{name}`は整数で指定してください（実際: `{raw}`）"))
            })?),
            Self::Enum { .. } => InputValue::String(raw.to_owned()),
        };
        self.validate_value(name, &value)?;
        Ok(value)
    }

    fn enum_values(&self) -> Option<&[String]> {
        match self {
            Self::Enum { values, .. } => Some(values),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum OperationSpec {
    Command { id: String, message: String },
    StateUpdate { id: String, message: String },
}

impl OperationSpec {
    pub fn id(&self) -> &str {
        match self {
            Self::Command { id, .. } | Self::StateUpdate { id, .. } => id,
        }
    }

    pub fn message(&self) -> &str {
        match self {
            Self::Command { message, .. } | Self::StateUpdate { message, .. } => message,
        }
    }

    pub fn requires_state(&self) -> bool {
        matches!(self, Self::StateUpdate { .. })
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MessageSpec {
    pub id: String,
    #[serde(default)]
    pub encoding: Option<String>,
    pub source: MessageSource,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum MessageSource {
    FixedTimings { path: PathBuf },
    EncodedData { data: Vec<u8> },
    StateFrame { model: String },
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum EncodingSpec {
    PulseDistance {
        id: String,
        frequency_hz: u32,
        bit_order: BitOrder,
        header: [u32; 2],
        zero: [u32; 2],
        one: [u32; 2],
        footer_mark_us: u32,
        sections: Vec<SectionSpec>,
    },
}

impl EncodingSpec {
    pub fn id(&self) -> &str {
        match self {
            Self::PulseDistance { id, .. } => id,
        }
    }

    pub fn pulse_count_for_bytes(&self, byte_length: usize) -> Result<usize> {
        match self {
            Self::PulseDistance { sections, .. } => {
                validate_sections(sections, byte_length)?;
                Ok(byte_length * 8 + sections.len() * 2)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum BitOrder {
    LsbFirst,
    MsbFirst,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SectionSpec {
    pub offset: usize,
    pub length: usize,
    pub trailing_space_us: u32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StateModelSpec {
    pub id: String,
    pub byte_length: usize,
    pub template_selector: String,
    pub templates: BTreeMap<String, PathBuf>,
    #[serde(default)]
    pub fields: Vec<FieldSpec>,
    #[serde(default)]
    pub checksums: Vec<ChecksumSpec>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FieldSpec {
    pub parameter: String,
    pub byte: usize,
    pub mask: u8,
    #[serde(default)]
    pub shift: u8,
    #[serde(default)]
    pub input_shift: u8,
    #[serde(default)]
    pub values: BTreeMap<String, u8>,
    #[serde(default)]
    pub transform: Option<FieldTransform>,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FieldTransform {
    Identity,
    UnsignedBitSlice,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum ChecksumSpec {
    Sum8 {
        start: usize,
        end_exclusive: usize,
        output: usize,
    },
    TwosComplementSum8 {
        start: usize,
        end_exclusive: usize,
        output: usize,
    },
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum ConstraintSpec {
    AllowedWhen {
        parameter: String,
        value: InputValue,
        when_parameter: String,
        when_values: Vec<InputValue>,
        #[serde(default)]
        message: Option<String>,
    },
    Implies {
        if_parameter: String,
        if_value: InputValue,
        then_parameter: String,
        then_value: InputValue,
        #[serde(default)]
        message: Option<String>,
    },
}

#[derive(Debug)]
pub struct ProfileBundle {
    root: PathBuf,
    profile_path: PathBuf,
    profile: ProfileV1,
}

impl ProfileBundle {
    pub fn load(path: impl AsRef<Path>) -> Result<Self> {
        let requested = path.as_ref();
        let profile_path = if requested.is_dir() {
            requested.join("profile.toml")
        } else {
            requested.to_path_buf()
        };
        let root = profile_path
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .to_path_buf();
        let input = std::fs::read_to_string(&profile_path).map_err(|source| Error::Read {
            path: profile_path.clone(),
            source,
        })?;
        let profile: ProfileV1 = toml::from_str(&input).map_err(|source| Error::Toml {
            path: profile_path.clone(),
            source,
        })?;
        let bundle = Self {
            root,
            profile_path,
            profile,
        };
        bundle.validate()?;
        Ok(bundle)
    }

    pub fn profile(&self) -> &ProfileV1 {
        &self.profile
    }

    pub fn profile_path(&self) -> &Path {
        &self.profile_path
    }

    pub fn parse_parameter_value(&self, name: &str, raw: &str) -> Result<InputValue> {
        let parameter = self.profile.parameters.get(name).ok_or_else(|| {
            Error::InvalidState(format!("未知のパラメーター`{name}`が指定されています"))
        })?;
        parameter.parse_value(name, raw)
    }

    pub fn resolve_asset(&self, relative: &Path) -> Result<PathBuf> {
        if relative.is_absolute()
            || relative
                .components()
                .any(|component| !matches!(component, Component::Normal(_)))
        {
            return Err(Error::InvalidProfile(format!(
                "資産パス`{}`はバンドル内の相対パスにしてください",
                relative.display()
            )));
        }
        let root = self
            .root
            .canonicalize()
            .map_err(|source| Error::Canonicalize {
                path: self.root.clone(),
                source,
            })?;
        let joined = self.root.join(relative);
        let resolved = joined
            .canonicalize()
            .map_err(|source| Error::Canonicalize {
                path: joined.clone(),
                source,
            })?;
        if !resolved.starts_with(&root) {
            return Err(Error::InvalidProfile(format!(
                "資産パス`{}`がバンドル外を参照しています",
                relative.display()
            )));
        }
        Ok(resolved)
    }

    pub fn read_template(&self, relative: &Path, byte_length: usize) -> Result<Vec<u8>> {
        let path = self.resolve_asset(relative)?;
        let input = std::fs::read_to_string(&path).map_err(|source| Error::Read {
            path: path.clone(),
            source,
        })?;
        let compact: String = input
            .chars()
            .filter(|character| !character.is_whitespace())
            .collect();
        if compact.len() % 2 != 0 || !compact.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(Error::InvalidProfile(format!(
                "テンプレート`{}`は偶数桁の16進数にしてください",
                relative.display()
            )));
        }
        let bytes = compact
            .as_bytes()
            .chunks_exact(2)
            .map(|pair| {
                let pair = std::str::from_utf8(pair).expect("ASCII hex was checked");
                u8::from_str_radix(pair, 16).expect("ASCII hex was checked")
            })
            .collect::<Vec<_>>();
        if bytes.len() != byte_length {
            return Err(Error::InvalidProfile(format!(
                "テンプレート`{}`は{}バイトですが、{}バイト必要です",
                relative.display(),
                bytes.len(),
                byte_length
            )));
        }
        Ok(bytes)
    }

    pub fn validate_values(&self, values: &BTreeMap<String, InputValue>) -> Result<()> {
        for name in values.keys() {
            if !self.profile.parameters.contains_key(name) {
                return Err(Error::InvalidState(format!(
                    "未知のパラメーター`{name}`が指定されています"
                )));
            }
        }
        for (name, parameter) in &self.profile.parameters {
            match values.get(name) {
                Some(value) => parameter.validate_value(name, value)?,
                None if parameter.required() => {
                    return Err(Error::InvalidState(format!(
                        "必須パラメーター`{name}`がありません"
                    )));
                }
                None => {}
            }
        }
        Ok(())
    }

    fn validate(&self) -> Result<()> {
        let profile = &self.profile;
        if profile.schema_version != SUPPORTED_SCHEMA_VERSION {
            return Err(Error::InvalidProfile(format!(
                "schema_version {}には対応していません（対応version: {SUPPORTED_SCHEMA_VERSION}）",
                profile.schema_version
            )));
        }
        validate_identifier("profile_id", &profile.profile_id)?;
        if profile.metadata.display_name.trim().is_empty()
            || profile.metadata.manufacturer.trim().is_empty()
            || profile.metadata.model.trim().is_empty()
            || profile.metadata.device_class.trim().is_empty()
        {
            return Err(Error::InvalidProfile(
                "metadataの文字列を空にはできません".into(),
            ));
        }
        if profile.operations.is_empty() || profile.messages.is_empty() {
            return Err(Error::InvalidProfile(
                "operationsとmessagesを空にはできません".into(),
            ));
        }
        for (name, parameter) in &profile.parameters {
            validate_identifier("parameter", name)?;
            match parameter {
                ParameterSpec::Integer {
                    minimum, maximum, ..
                } if minimum > maximum => {
                    return Err(Error::InvalidProfile(format!(
                        "パラメーター`{name}`のminimumがmaximumを超えています"
                    )));
                }
                ParameterSpec::Enum { values, .. } => {
                    if values.is_empty() || unique(values.iter().map(String::as_str)).is_err() {
                        return Err(Error::InvalidProfile(format!(
                            "パラメーター`{name}`のenum値は空でない一意な値にしてください"
                        )));
                    }
                }
                _ => {}
            }
        }

        unique(profile.operations.iter().map(OperationSpec::id))?;
        unique(profile.messages.iter().map(|message| message.id.as_str()))?;
        unique(profile.encodings.iter().map(EncodingSpec::id))?;
        unique(profile.state_models.iter().map(|model| model.id.as_str()))?;

        for operation in &profile.operations {
            validate_identifier("operation", operation.id())?;
            let message = self.message(operation.message()).ok_or_else(|| {
                Error::InvalidProfile(format!(
                    "操作`{}`が未知のメッセージ`{}`を参照しています",
                    operation.id(),
                    operation.message()
                ))
            })?;
            match (operation, &message.source) {
                (OperationSpec::StateUpdate { .. }, MessageSource::StateFrame { .. })
                | (OperationSpec::Command { .. }, MessageSource::FixedTimings { .. })
                | (OperationSpec::Command { .. }, MessageSource::EncodedData { .. }) => {}
                (OperationSpec::StateUpdate { .. }, _) => {
                    return Err(Error::InvalidProfile(format!(
                        "state-update操作`{}`にはstate-frameメッセージが必要です",
                        operation.id()
                    )));
                }
                (OperationSpec::Command { .. }, _) => {
                    return Err(Error::InvalidProfile(format!(
                        "command操作`{}`でこのメッセージ形式は使用できません",
                        operation.id()
                    )));
                }
            }
        }
        for message in &profile.messages {
            validate_identifier("message", &message.id)?;
            match &message.source {
                MessageSource::FixedTimings { path } => {
                    if message.encoding.is_some() {
                        return Err(Error::InvalidProfile(format!(
                            "固定タイミングメッセージ`{}`にencodingは指定できません",
                            message.id
                        )));
                    }
                    self.resolve_asset(path)?;
                }
                MessageSource::EncodedData { data } => {
                    let Some(encoding_id) = message.encoding.as_deref() else {
                        return Err(Error::InvalidProfile(format!(
                            "符号化データメッセージ`{}`にはencodingが必要です",
                            message.id
                        )));
                    };
                    if data.is_empty() {
                        return Err(Error::InvalidProfile(format!(
                            "符号化データメッセージ`{}`のdataを空にはできません",
                            message.id
                        )));
                    }
                    let encoding = self.encoding(encoding_id).ok_or_else(|| {
                        Error::InvalidProfile(format!(
                            "メッセージ`{}`が未知のencoding`{encoding_id}`を参照しています",
                            message.id
                        ))
                    })?;
                    let pulses = encoding.pulse_count_for_bytes(data.len())?;
                    if pulses > MAX_PULSES {
                        return Err(Error::InvalidProfile(format!(
                            "メッセージ`{}`は{pulses}パルスとなり、上限{MAX_PULSES}を超えます",
                            message.id
                        )));
                    }
                }
                MessageSource::StateFrame { model } => {
                    let Some(encoding_id) = message.encoding.as_deref() else {
                        return Err(Error::InvalidProfile(format!(
                            "状態フレームメッセージ`{}`にはencodingが必要です",
                            message.id
                        )));
                    };
                    let encoding = self.encoding(encoding_id).ok_or_else(|| {
                        Error::InvalidProfile(format!(
                            "メッセージ`{}`が未知のencoding`{encoding_id}`を参照しています",
                            message.id
                        ))
                    })?;
                    let state_model = self.state_model(model).ok_or_else(|| {
                        Error::InvalidProfile(format!(
                            "メッセージ`{}`が未知の状態モデル`{model}`を参照しています",
                            message.id
                        ))
                    })?;
                    let pulses = encoding.pulse_count_for_bytes(state_model.byte_length)?;
                    if pulses > MAX_PULSES {
                        return Err(Error::InvalidProfile(format!(
                            "メッセージ`{}`は{pulses}パルスとなり、上限{MAX_PULSES}を超えます",
                            message.id
                        )));
                    }
                }
            }
        }
        for encoding in &profile.encodings {
            validate_encoding(encoding)?;
        }
        for model in &profile.state_models {
            self.validate_state_model(model)?;
        }
        for constraint in &profile.constraints {
            validate_constraint(&profile.parameters, constraint)?;
        }
        Ok(())
    }

    fn validate_state_model(&self, model: &StateModelSpec) -> Result<()> {
        validate_identifier("state model", &model.id)?;
        if model.byte_length == 0 {
            return Err(Error::InvalidProfile(format!(
                "状態モデル`{}`のbyte_lengthを0にはできません",
                model.id
            )));
        }
        let selector = self
            .profile
            .parameters
            .get(&model.template_selector)
            .ok_or_else(|| {
                Error::InvalidProfile(format!(
                    "状態モデル`{}`のtemplate_selector`{}`が未知です",
                    model.id, model.template_selector
                ))
            })?;
        let selector_values = selector.enum_values().ok_or_else(|| {
            Error::InvalidProfile(format!(
                "状態モデル`{}`のtemplate_selectorはenumパラメーターにしてください",
                model.id
            ))
        })?;
        for value in selector_values {
            let path = model.templates.get(value).ok_or_else(|| {
                Error::InvalidProfile(format!(
                    "状態モデル`{}`にselector値`{value}`のテンプレートがありません",
                    model.id
                ))
            })?;
            self.read_template(path, model.byte_length)?;
        }
        for template in model.templates.keys() {
            if !selector_values.contains(template) {
                return Err(Error::InvalidProfile(format!(
                    "状態モデル`{}`に未知のselector値`{template}`のテンプレートがあります",
                    model.id
                )));
            }
        }

        let mut used_masks: BTreeMap<usize, u8> = BTreeMap::new();
        for field in &model.fields {
            let parameter = self
                .profile
                .parameters
                .get(&field.parameter)
                .ok_or_else(|| {
                    Error::InvalidProfile(format!(
                        "状態モデル`{}`のfieldが未知のパラメーター`{}`を参照しています",
                        model.id, field.parameter
                    ))
                })?;
            if field.byte >= model.byte_length
                || field.mask == 0
                || field.shift > 7
                || field.input_shift > 63
            {
                return Err(Error::InvalidProfile(format!(
                    "状態モデル`{}`のパラメーター`{}`のbyte/mask/shiftが不正です",
                    model.id, field.parameter
                )));
            }
            let used = used_masks.entry(field.byte).or_default();
            if *used & field.mask != 0 {
                return Err(Error::InvalidProfile(format!(
                    "状態モデル`{}`のbyte {}でfield maskが重複しています",
                    model.id, field.byte
                )));
            }
            *used |= field.mask;
            match (parameter, field.transform, field.values.is_empty()) {
                (ParameterSpec::Integer { .. }, Some(FieldTransform::Identity), true)
                    if field.input_shift == 0 => {}
                (ParameterSpec::Integer { .. }, Some(FieldTransform::UnsignedBitSlice), true) => {}
                (ParameterSpec::Integer { .. }, _, _) => {
                    return Err(Error::InvalidProfile(format!(
                        "整数パラメーター`{}`にはtransform = identityまたはunsigned-bit-sliceを正しく指定してください",
                        field.parameter
                    )));
                }
                (_, None, false) if field.input_shift == 0 => {}
                _ => {
                    return Err(Error::InvalidProfile(format!(
                        "パラメーター`{}`にはvaluesを指定してください",
                        field.parameter
                    )));
                }
            }
            for encoded in field.values.values() {
                let shifted = u16::from(*encoded) << field.shift;
                if shifted & !u16::from(field.mask) != 0 {
                    return Err(Error::InvalidProfile(format!(
                        "パラメーター`{}`の値{encoded}をmask {:#04x}へ格納できません",
                        field.parameter, field.mask
                    )));
                }
            }
        }
        for checksum in &model.checksums {
            match checksum {
                ChecksumSpec::Sum8 {
                    start,
                    end_exclusive,
                    output,
                }
                | ChecksumSpec::TwosComplementSum8 {
                    start,
                    end_exclusive,
                    output,
                } if start < end_exclusive
                    && *end_exclusive <= model.byte_length
                    && *output < model.byte_length
                    && !(*start..*end_exclusive).contains(output) => {}
                ChecksumSpec::Sum8 { .. } | ChecksumSpec::TwosComplementSum8 { .. } => {
                    return Err(Error::InvalidProfile(format!(
                        "状態モデル`{}`のchecksum範囲が不正です",
                        model.id
                    )));
                }
            }
        }
        Ok(())
    }

    pub fn operation(&self, id: &str) -> Option<&OperationSpec> {
        self.profile
            .operations
            .iter()
            .find(|operation| operation.id() == id)
    }

    pub fn message(&self, id: &str) -> Option<&MessageSpec> {
        self.profile
            .messages
            .iter()
            .find(|message| message.id == id)
    }

    pub fn encoding(&self, id: &str) -> Option<&EncodingSpec> {
        self.profile
            .encodings
            .iter()
            .find(|encoding| encoding.id() == id)
    }

    pub fn state_model(&self, id: &str) -> Option<&StateModelSpec> {
        self.profile
            .state_models
            .iter()
            .find(|model| model.id == id)
    }
}

fn validate_identifier(kind: &str, value: &str) -> Result<()> {
    if value.is_empty()
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
    {
        return Err(Error::InvalidProfile(format!(
            "{kind}のID`{value}`には英数字、`.`、`-`、`_`だけを使用してください"
        )));
    }
    Ok(())
}

fn unique<'a>(values: impl Iterator<Item = &'a str>) -> Result<()> {
    let mut seen = BTreeSet::new();
    for value in values {
        if !seen.insert(value) {
            return Err(Error::InvalidProfile(format!(
                "ID`{value}`が重複しています"
            )));
        }
    }
    Ok(())
}

fn validate_encoding(encoding: &EncodingSpec) -> Result<()> {
    match encoding {
        EncodingSpec::PulseDistance {
            id,
            frequency_hz,
            header,
            zero,
            one,
            footer_mark_us,
            sections,
            ..
        } => {
            validate_identifier("encoding", id)?;
            if !(MIN_FREQUENCY_HZ..=MAX_FREQUENCY_HZ).contains(frequency_hz) {
                return Err(Error::InvalidProfile(format!(
                    "encoding`{id}`のfrequency_hzは{MIN_FREQUENCY_HZ}〜{MAX_FREQUENCY_HZ}にしてください"
                )));
            }
            if header.contains(&0)
                || zero.contains(&0)
                || one.contains(&0)
                || *footer_mark_us == 0
                || sections.is_empty()
                || sections
                    .iter()
                    .any(|section| section.length == 0 || section.trailing_space_us == 0)
            {
                return Err(Error::InvalidProfile(format!(
                    "encoding`{id}`のタイミングとセクションは0より大きくしてください"
                )));
            }
        }
    }
    Ok(())
}

fn validate_sections(sections: &[SectionSpec], byte_length: usize) -> Result<()> {
    let mut covered = vec![false; byte_length];
    for section in sections {
        let end = section.offset.checked_add(section.length).ok_or_else(|| {
            Error::InvalidProfile("sectionのoffset + lengthがオーバーフローしました".into())
        })?;
        if end > byte_length {
            return Err(Error::InvalidProfile(format!(
                "section {}..{end}がフレーム長{byte_length}を超えています",
                section.offset
            )));
        }
        for (index, slot) in covered
            .iter_mut()
            .enumerate()
            .take(end)
            .skip(section.offset)
        {
            if *slot {
                return Err(Error::InvalidProfile(format!(
                    "sectionのbyte {index}が重複しています"
                )));
            }
            *slot = true;
        }
    }
    if let Some(index) = covered.iter().position(|covered| !covered) {
        return Err(Error::InvalidProfile(format!(
            "sectionに含まれないbyte {index}があります"
        )));
    }
    Ok(())
}

fn validate_constraint(
    parameters: &BTreeMap<String, ParameterSpec>,
    constraint: &ConstraintSpec,
) -> Result<()> {
    let validate = |name: &str, value: &InputValue| {
        parameters
            .get(name)
            .ok_or_else(|| {
                Error::InvalidProfile(format!(
                    "constraintが未知のパラメーター`{name}`を参照しています"
                ))
            })?
            .validate_value(name, value)
            .map_err(|error| Error::InvalidProfile(error.to_string()))
    };
    match constraint {
        ConstraintSpec::AllowedWhen {
            parameter,
            value,
            when_parameter,
            when_values,
            ..
        } => {
            validate(parameter, value)?;
            if when_values.is_empty() {
                return Err(Error::InvalidProfile(
                    "allowed-whenのwhen_valuesを空にはできません".into(),
                ));
            }
            for when_value in when_values {
                validate(when_parameter, when_value)?;
            }
        }
        ConstraintSpec::Implies {
            if_parameter,
            if_value,
            then_parameter,
            then_value,
            ..
        } => {
            validate(if_parameter, if_value)?;
            validate(then_parameter, then_value)?;
        }
    }
    Ok(())
}
