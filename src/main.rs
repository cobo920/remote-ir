use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{ArgGroup, Args, Parser, Subcommand};
use remote_ir::{
    BtoIrCliBackend, Error, ProfileBundle, RenderResult, Result, TransmissionBackend, ValueMap,
    format_hex, load_values, render_operation,
};

#[derive(Debug, Parser)]
#[command(
    name = "remote-ir",
    version,
    about = "プロファイルから赤外線波形を生成・送信する上位ツール",
    arg_required_else_help = true
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// プロファイルを検査する
    Profile(ProfileArgs),
    /// 操作を解決してbto-ir-timings JSONを生成する（送信はしない）
    Render(RenderArgs),
    /// 操作を解決し、bto-ir CLIを通じて送信する
    Send(SendArgs),
}

#[derive(Debug, Args)]
struct ProfileArgs {
    #[command(subcommand)]
    command: ProfileCommand,
}

#[derive(Debug, Subcommand)]
enum ProfileCommand {
    /// profile.tomlと参照資産を検証する
    Validate {
        /// プロファイルバンドルのディレクトリ、またはprofile.toml
        profile: PathBuf,
    },
}

#[derive(Debug, Args)]
struct ResolveArgs {
    /// プロファイルバンドルのディレクトリ、またはprofile.toml
    #[arg(long)]
    profile: PathBuf,

    /// 実行するoperation ID。省略時は、操作が1つだけなら自動選択
    #[arg(long)]
    operation: Option<String>,

    /// 目標状態を指定するTOML。--setと併用すると基底状態になる
    #[arg(long)]
    state: Option<PathBuf>,

    /// 状態値をNAME=VALUEで直接指定する。複数指定でき、--stateより優先
    #[arg(long = "set", value_name = "NAME=VALUE")]
    set_values: Vec<String>,
}

#[derive(Debug, Args)]
struct RenderArgs {
    #[command(flatten)]
    resolve: ResolveArgs,

    /// bto-ir-timings JSONの出力先。省略時は標準出力
    #[arg(short, long)]
    output: Option<PathBuf>,

    /// 解決後の状態、フレーム、パルス数などを標準エラーへ表示
    #[arg(long)]
    inspect: bool,
}

#[derive(Debug, Args)]
#[command(group(
    ArgGroup::new("send-mode")
        .required(true)
        .args(["dry_run", "execute"])
))]
struct SendArgs {
    #[command(flatten)]
    resolve: ResolveArgs,

    /// bto-ir実行ファイルのパスまたはコマンド名
    #[arg(long, default_value = "bto-ir")]
    bto_ir: PathBuf,

    /// 使用するbto-irのhidraw deviceまたはudevの安定symlink
    #[arg(long)]
    device: Option<PathBuf>,

    /// 操作全体の送信回数
    #[arg(long, default_value_t = 1, value_parser = parse_repeat)]
    repeat: u16,

    /// bto-irへ実送信させず、生成データの受理だけを検証する
    #[arg(long)]
    dry_run: bool,

    /// 内容を確認済みとして、bto-irに実送信を許可する
    #[arg(long)]
    execute: bool,

    /// bto-irの詳細出力レベル。複数指定可能
    #[arg(long, action = clap::ArgAction::Count)]
    bto_verbose: u8,

    /// 解決後の状態、フレーム、パルス数などを標準エラーへ表示
    #[arg(long)]
    inspect: bool,
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("エラー: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<()> {
    match cli.command {
        Command::Profile(args) => match args.command {
            ProfileCommand::Validate { profile } => validate_profile(&profile),
        },
        Command::Render(args) => render(args),
        Command::Send(args) => send(args),
    }
}

fn validate_profile(path: &Path) -> Result<()> {
    let bundle = ProfileBundle::load(path)?;
    let profile = bundle.profile();
    println!(
        "{}: OK（{} operations、{} messages、{} encodings、{} state models）",
        profile.profile_id,
        profile.operations.len(),
        profile.messages.len(),
        profile.encodings.len(),
        profile.state_models.len()
    );
    Ok(())
}

fn resolve(args: &ResolveArgs) -> Result<(ProfileBundle, RenderResult)> {
    let bundle = ProfileBundle::load(&args.profile)?;
    let operation_id = match &args.operation {
        Some(operation) => operation.clone(),
        None if bundle.profile().operations.len() == 1 => {
            bundle.profile().operations[0].id().to_owned()
        }
        None => {
            return Err(Error::InvalidState(
                "複数の操作があります。--operationで指定してください".into(),
            ));
        }
    };
    let mut values = match &args.state {
        Some(path) => load_values(path)?,
        None => ValueMap::new(),
    };
    for assignment in &args.set_values {
        let (name, raw) = assignment.split_once('=').ok_or_else(|| {
            Error::InvalidState(format!(
                "`--set {assignment}`は`--set NAME=VALUE`形式で指定してください"
            ))
        })?;
        if name.is_empty() {
            return Err(Error::InvalidState(
                "`--set`のパラメーター名を空にはできません".into(),
            ));
        }
        let value = bundle.parse_parameter_value(name, raw)?;
        values.insert(name.to_owned(), value);
    }
    let result = render_operation(&bundle, &operation_id, &values)?;
    Ok((bundle, result))
}

fn report_resolution(bundle: &ProfileBundle, result: &RenderResult, inspect: bool) -> Result<()> {
    for adjustment in &result.adjustments {
        eprintln!(
            "調整: {}: {} -> {}（{}）",
            adjustment.parameter, adjustment.previous, adjustment.current, adjustment.reason
        );
    }
    if !inspect {
        return Ok(());
    }
    if !result.resolved_values.is_empty() {
        eprintln!("state:");
        for (name, value) in &result.resolved_values {
            eprintln!("  {name} = {}", serde_json::to_string(value)?);
        }
    }
    let signal = result.only_signal()?;
    eprintln!("profile:   {}", bundle.profile().profile_id);
    eprintln!("operation: {}", result.operation_id);
    if let Some(frame) = &result.frame {
        eprintln!("frame:     {}", format_hex(frame));
        eprintln!("bytes:     {}", frame.len());
    }
    eprintln!("frequency: {} Hz", signal.frequency_hz);
    eprintln!("pulses:    {}", signal.pulses.len());
    eprintln!("duration:  {} us", signal.duration_us());
    Ok(())
}

fn render(args: RenderArgs) -> Result<()> {
    let (bundle, result) = resolve(&args.resolve)?;
    report_resolution(&bundle, &result, args.inspect)?;
    let output = serde_json::to_string_pretty(&result.only_signal()?.to_document())?;
    match args.output {
        Some(path) => {
            fs::write(&path, format!("{output}\n")).map_err(|source| Error::Write { path, source })
        }
        None => {
            println!("{output}");
            Ok(())
        }
    }
}

fn send(args: SendArgs) -> Result<()> {
    let (bundle, result) = resolve(&args.resolve)?;
    report_resolution(&bundle, &result, args.inspect || args.execute)?;
    let backend = BtoIrCliBackend {
        program: args.bto_ir,
        device: args.device,
        repeat: args.repeat,
        dry_run: args.dry_run,
        verbose: args.bto_verbose,
    };
    let outputs = backend.transmit(&result.plan)?;
    let mut stdout = io::stdout().lock();
    let mut stderr = io::stderr().lock();
    for output in outputs {
        stderr.write_all(&output.stderr)?;
        stdout.write_all(&output.stdout)?;
    }
    stdout.flush()?;
    stderr.flush()?;
    Ok(())
}

fn parse_repeat(value: &str) -> std::result::Result<u16, String> {
    let repeat = value
        .parse::<u16>()
        .map_err(|_| "repeatは1〜100の整数で指定してください".to_owned())?;
    if !(1..=100).contains(&repeat) {
        return Err("repeatは1〜100の範囲にしてください".into());
    }
    Ok(repeat)
}
