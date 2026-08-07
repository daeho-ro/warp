//! Context chips built into Warp

use chrono::Local;
use warp_util::path::user_friendly_path;

use super::ChipValue;
use super::context_chip::{GeneratorContext, ShellCommand, ShellCommandGenerator};
use crate::terminal::shell::ShellType;

#[cfg(test)]
#[path = "builtins_tests.rs"]
mod tests;

/// Generator function for the current working directory.
pub fn working_directory(ctx: &GeneratorContext) -> Option<ChipValue> {
    let pwd = ctx.active_block_metadata.current_working_directory()?;
    let home_dir = ctx.active_session.and_then(|session| session.home_dir());
    Some(ChipValue::Text(
        user_friendly_path(pwd, home_dir).to_string(),
    ))
}

/// Generator function that always shows the username.
pub fn username(ctx: &GeneratorContext) -> Option<ChipValue> {
    ctx.active_session
        .map(|session| ChipValue::Text(session.user().to_owned()))
}

/// Generator function that always shows the host name.
pub fn hostname(ctx: &GeneratorContext) -> Option<ChipValue> {
    ctx.active_session
        .map(|session| ChipValue::Text(session.hostname().to_owned()))
}

/// Generator function that shows the current Python virtual environment.
pub fn virtual_environment(ctx: &GeneratorContext) -> Option<ChipValue> {
    ctx.current_environment
        .python_virtualenv()
        .cloned()
        .map(ChipValue::Text)
}

/// Generator function that shows the current Anaconda/conda environment.
pub fn conda_environment(ctx: &GeneratorContext) -> Option<ChipValue> {
    ctx.current_environment
        .conda_environment()
        .cloned()
        .map(ChipValue::Text)
}

/// Generator function that shows the current Node.js version.
pub fn node_version(ctx: &GeneratorContext) -> Option<ChipValue> {
    ctx.current_environment
        .node_version()
        .cloned()
        .map(ChipValue::Text)
}

/// Generator function that shows the current date.
pub fn date(_: &GeneratorContext) -> Option<ChipValue> {
    Some(ChipValue::Text(
        Local::now().format("%a %b %d %Y").to_string(),
    ))
}

/// Generator function that shows the current time in 12-hour format.
pub fn time12(_: &GeneratorContext) -> Option<ChipValue> {
    Some(ChipValue::Text(Local::now().format("%I:%M %P").to_string()))
}

/// Generator function that shows the current time in 24-hour format.
pub fn time24(_: &GeneratorContext) -> Option<ChipValue> {
    Some(ChipValue::Text(Local::now().format("%H:%M").to_string()))
}

/// Generator function that shows the current 12-hour time with seconds.
pub fn time12_with_seconds(_: &GeneratorContext) -> Option<ChipValue> {
    Some(ChipValue::Text(
        Local::now().format("%I:%M:%S %P").to_string(),
    ))
}

/// Generator function that shows the current 24-hour time with seconds.
pub fn time24_with_seconds(_: &GeneratorContext) -> Option<ChipValue> {
    Some(ChipValue::Text(Local::now().format("%H:%M:%S").to_string()))
}

/// Generator function for SSH session chip.
pub fn ssh_session(ctx: &GeneratorContext) -> Option<ChipValue> {
    let session = ctx.active_session?;
    if session.is_ssh_wrapper_session()
        || matches!(
            session.session_type(),
            crate::terminal::model::session::SessionType::WarpifiedRemote { .. }
        )
    {
        let user = session.user();
        Some(ChipValue::Text(format!("{}@{}", user, session.hostname())))
    } else {
        None
    }
}

/// Generator function for Subshell session chip.
pub fn subshell(ctx: &GeneratorContext) -> Option<ChipValue> {
    let session = ctx.active_session?;
    let subshell_info = session.subshell_info().as_ref()?;

    let session_type = if let Some(env_var_collection_name) = &subshell_info.env_var_collection_name
    {
        env_var_collection_name.clone()
    } else {
        subshell_info
            .spawning_command
            .split_whitespace()
            .next()
            .unwrap_or("subshell")
            .to_string()
    };
    Some(ChipValue::Text(session_type))
}

/// Generator function that shows the current Git branch.
pub fn shell_git_branch() -> ShellCommandGenerator {
    // Note this command must stay in sync with how PrecmdValue::git_branch is generated in the
    // bootstrap scripts, at least until that is removed.
    const SH_COMMAND: &str = "GIT_OPTIONAL_LOCKS=0 git symbolic-ref --short HEAD 2> /dev/null || \
     GIT_OPTIONAL_LOCKS=0 git rev-parse --short HEAD 2> /dev/null";
    let pwsh_command = safe_git_powershell(
        "git symbolic-ref --short HEAD  2>$null; \
            if ($? -eq $false) { \
                git rev-parse --short HEAD 2>$null; \
            }",
    );

    let command = ShellCommand::shell_specific([
        (ShellType::PowerShell, pwsh_command),
        (ShellType::Bash, SH_COMMAND.to_string()),
        (ShellType::Zsh, SH_COMMAND.to_string()),
        (ShellType::Fish, SH_COMMAND.to_string()),
    ]);

    ShellCommandGenerator::new(command, Some(vec!["git".to_owned()]))
}

pub fn shell_other_git_branches() -> ShellCommandGenerator {
    const SH_COMMAND: &str = "git --no-optional-locks branch --no-color --sort=-committerdate; \
        printf '\\036\\n'; \
        git --no-optional-locks worktree list --porcelain";
    let pwsh_command = safe_git_powershell(
        "git --no-optional-locks branch --no-color --sort=-committerdate; \
        [char]30; \
        git --no-optional-locks worktree list --porcelain",
    );

    let command = ShellCommand::shell_specific([
        (ShellType::PowerShell, pwsh_command),
        (ShellType::Bash, SH_COMMAND.to_string()),
        (ShellType::Zsh, SH_COMMAND.to_string()),
        (ShellType::Fish, SH_COMMAND.to_string()),
    ]);

    ShellCommandGenerator::new(command, Some(vec!["git".to_owned()]))
}

pub fn shell_git_branch_status() -> ShellCommandGenerator {
    const SH_COMMAND: &str = "\
        sh -c 'branch=$(GIT_OPTIONAL_LOCKS=0 git symbolic-ref --short HEAD 2>/dev/null || \
        GIT_OPTIONAL_LOCKS=0 git rev-parse --short HEAD 2>/dev/null) || exit 1; \
        [ -n \"$branch\" ] || exit 1; \
        display_count() { if [ \"$1\" -gt 999 ]; then printf \"999+\"; else printf \"%s\" \"$1\"; fi; }; \
        if counts=$(GIT_OPTIONAL_LOCKS=0 git rev-list --left-right --cherry-mark --count HEAD...@{u} 2>/dev/null); then \
            set -- $counts; \
            ahead=${1:-0}; behind=${2:-0}; equivalent=${3:-0}; status=\"\"; \
            if [ \"$ahead\" -eq 0 ] && [ \"$behind\" -eq 0 ] && [ \"$equivalent\" -gt 0 ]; then \
                status=\"⇅\"; \
            else \
                if [ \"$ahead\" -gt 0 ]; then status=\"↑$(display_count \"$ahead\")\"; fi; \
                if [ \"$behind\" -gt 0 ]; then \
                    behind_status=\"↓$(display_count \"$behind\")\"; \
                    if [ -n \"$status\" ]; then status=\"$status $behind_status\"; else status=\"$behind_status\"; fi; \
                fi; \
            fi; \
            if [ -n \"$status\" ]; then printf \"%s • %s\\n\" \"$branch\" \"$status\"; else printf \"%s\\n\" \"$branch\"; fi; \
        else \
            printf \"%s\\n\" \"$branch\"; \
        fi'";
    let pwsh_command = safe_git_powershell(
        "$branch = git symbolic-ref --short HEAD 2>$null; \
        if ($LASTEXITCODE -ne 0 -or -not $branch) { \
            $branch = git rev-parse --short HEAD 2>$null; \
        } \
        if ($LASTEXITCODE -ne 0 -or -not $branch) { throw } \
        function Format-GitCount($count) { if ($count -gt 999) { '999+' } else { [string]$count } } \
        $counts = git rev-list --left-right --cherry-mark --count 'HEAD...@{u}' 2>$null; \
        if ($LASTEXITCODE -eq 0 -and $counts) { \
            $parts = $counts -split '\\s+'; \
            if ($parts.Length -ge 2) { \
                $ahead = [int]$parts[0]; \
                $behind = [int]$parts[1]; \
                $equivalent = if ($parts.Length -ge 3) { [int]$parts[2] } else { 0 }; \
                $status = @(); \
                if ($ahead -eq 0 -and $behind -eq 0 -and $equivalent -gt 0) { \
                    $status += '⇅'; \
                } else { \
                    if ($ahead -gt 0) { $status += \"↑$(Format-GitCount $ahead)\" } \
                    if ($behind -gt 0) { $status += \"↓$(Format-GitCount $behind)\" } \
                } \
                if ($status.Count -gt 0) { \"$branch • $($status -join ' ')\" } else { $branch } \
            } else { \
                $branch; \
            } \
        } else { \
            $branch; \
            $global:LASTEXITCODE = 0; \
        }",
    );

    let command = ShellCommand::shell_specific([
        (ShellType::PowerShell, pwsh_command),
        (ShellType::Bash, SH_COMMAND.to_string()),
        (ShellType::Zsh, SH_COMMAND.to_string()),
        (ShellType::Fish, SH_COMMAND.to_string()),
    ]);

    ShellCommandGenerator::new(command, Some(vec!["git".to_owned()]))
}

/// Generator function to get summary of git diff (num files changed and num lines changed).
///
/// Used as a remote-session fallback when GitRepoStatusModel is unavailable.
pub fn shell_git_line_changes() -> ShellCommandGenerator {
    const GIT_COMMAND: &str =
        "GIT_OPTIONAL_LOCKS=0 git -c diff.autoRefreshIndex=false diff --shortstat HEAD";

    let command = ShellCommand::shell_specific([
        (ShellType::Bash, GIT_COMMAND.to_string()),
        (ShellType::Zsh, GIT_COMMAND.to_string()),
        (ShellType::Fish, GIT_COMMAND.to_string()),
        (
            ShellType::PowerShell,
            safe_git_powershell("git -c diff.autoRefreshIndex=false diff --shortstat HEAD"),
        ),
    ]);

    ShellCommandGenerator::new(command, Some(vec!["git".to_owned()]))
}

pub fn kubernetes_current_context() -> ShellCommandGenerator {
    ShellCommandGenerator::new(
        ShellCommand::portable("kubectl config current-context"),
        Some(vec!["kubectl".to_owned()]),
    )
}

/// Generator function that shows a label for the AWS credentials the shell is using.
///
/// The value is sourced from the shell's precmd-reported environment rather than from a
/// shell command, so it tracks `export AWS_PROFILE=...` in the user's interactive shell
/// without spawning a process on every prompt. See the `aws_profile` field on
/// `PromptMetadata` for how the shell resolves it. Falls back to `default`, which is the
/// profile the AWS SDKs use when no profile-selection variable is set.
pub fn aws_profile(ctx: &GeneratorContext) -> Option<ChipValue> {
    let profile = ctx
        .current_environment
        .aws_profile()
        .cloned()
        .unwrap_or_else(|| "default".to_string());
    Some(ChipValue::Text(profile))
}

/// Generator function that lists every AWS profile declared in `~/.aws/config` and
/// `~/.aws/credentials`. Used to populate the AWS Profile chip's picker menu.
///
/// The two files use different section conventions, so they are parsed separately: in
/// `config` only `[profile X]` and `[default]` name profiles (`[sso-session X]` and
/// `[services X]` are configuration blocks), while in `credentials` every `[X]` is a
/// profile. Results are whitespace-trimmed, `\r`-stripped (config files authored on
/// Windows) and de-duplicated, preserving first-seen order.
///
/// Both file paths come from the environment, so they are passed to `sed` via stdin
/// redirection rather than as operands. `sed 'script' -- "$path"` is *not* a portable way
/// to guard against a path starting with `-`: BSD `sed` (macOS) stops option parsing at
/// the positional script, so it treats the `--` as a file operand and exits non-zero with
/// `sed: --: No such file or directory`. Redirection has no such ambiguity on either
/// BSD or GNU `sed`.
///
/// Each command must stay on a single line: in-band generator commands are written to the
/// pty as one single-quoted argument to `warp_run_generator_command`, so an embedded
/// newline would be delivered to the shell as a keypress mid-command.
pub fn aws_profiles_list() -> ShellCommandGenerator {
    const CONFIG_SED: &str = concat!(
        r"-e 's/^[[:space:]]*\[profile[[:space:]][[:space:]]*\(.*\)\][[:space:]]*$/\1/p' ",
        r"-e 's/^[[:space:]]*\[[[:space:]]*\(default\)[[:space:]]*\][[:space:]]*$/\1/p'",
    );
    const CREDENTIALS_SED: &str = r"-e 's/^[[:space:]]*\[\([^]]*\)\][[:space:]]*$/\1/p'";
    // Trims surrounding whitespace (including a trailing `\r`), drops blank lines, and
    // de-duplicates while preserving order.
    const NORMALIZE_AWK: &str = r#"awk '{ gsub(/^[ \t\r]+|[ \t\r]+$/, "") } NF && !seen[$0]++'"#;

    // The paths are inlined rather than assigned to helper variables so the command leaves
    // no variables behind in the user's interactive shell.
    const SH_CONFIG_PATH: &str = r#""${AWS_CONFIG_FILE:-$HOME/.aws/config}""#;
    const SH_CREDENTIALS_PATH: &str = r#""${AWS_SHARED_CREDENTIALS_FILE:-$HOME/.aws/credentials}""#;
    let sh_command = format!(
        concat!(
            "{{ if [ -f {cfg} ]; then sed -n {config_sed} < {cfg}; fi; ",
            "if [ -f {crd} ]; then sed -n {credentials_sed} < {crd}; fi; }} | {normalize}",
        ),
        cfg = SH_CONFIG_PATH,
        crd = SH_CREDENTIALS_PATH,
        config_sed = CONFIG_SED,
        credentials_sed = CREDENTIALS_SED,
        normalize = NORMALIZE_AWK,
    );

    // Fish has neither POSIX `${VAR:-fallback}` expansion nor `[ ... ]`, so the paths are
    // resolved up front with fish's own syntax, using block-local variables. `begin ... end`
    // groups the two readers so the pipe applies to their combined output.
    let fish_command = format!(
        concat!(
            r#"set -l _warp_aws_cfg $AWS_CONFIG_FILE; test -n "$_warp_aws_cfg"; or set _warp_aws_cfg "$HOME/.aws/config"; "#,
            r#"set -l _warp_aws_crd $AWS_SHARED_CREDENTIALS_FILE; test -n "$_warp_aws_crd"; or set _warp_aws_crd "$HOME/.aws/credentials"; "#,
            r#"begin; if test -f "$_warp_aws_cfg"; sed -n {config_sed} < "$_warp_aws_cfg"; end; "#,
            r#"if test -f "$_warp_aws_crd"; sed -n {credentials_sed} < "$_warp_aws_crd"; end; end | {normalize}"#,
        ),
        config_sed = CONFIG_SED,
        credentials_sed = CREDENTIALS_SED,
        normalize = NORMALIZE_AWK,
    );

    // PowerShell cannot rely on `sed`/`awk` being installed, so it does the parsing,
    // trimming and de-duplication natively. `-LiteralPath` keeps paths containing `[` or
    // `]` from being treated as wildcards, and `Get-Content` already strips the line
    // terminator, so no explicit `\r` handling is needed.
    const PWSH_COMMAND: &str = concat!(
        r"$cfg = if ($env:AWS_CONFIG_FILE) { $env:AWS_CONFIG_FILE } else { Join-Path $HOME '.aws/config' }; ",
        r"$crd = if ($env:AWS_SHARED_CREDENTIALS_FILE) { $env:AWS_SHARED_CREDENTIALS_FILE } else { Join-Path $HOME '.aws/credentials' }; ",
        r"$seen = @{}; ",
        r"if (Test-Path -LiteralPath $cfg) { Get-Content -LiteralPath $cfg | ForEach-Object { ",
        r"$name = $null; ",
        r"if ($_ -match '^\s*\[profile\s+(.+?)\s*\]\s*$') { $name = $Matches[1] } ",
        r"elseif ($_ -match '^\s*\[\s*(default)\s*\]\s*$') { $name = $Matches[1] }; ",
        r"if ($name -and -not $seen.ContainsKey($name)) { $seen[$name] = $true; $name } } }; ",
        r"if (Test-Path -LiteralPath $crd) { Get-Content -LiteralPath $crd | ForEach-Object { ",
        r"if ($_ -match '^\s*\[\s*([^]]+?)\s*\]\s*$') { ",
        r"$name = $Matches[1]; ",
        r"if (-not $seen.ContainsKey($name)) { $seen[$name] = $true; $name } } } }",
    );

    let command = ShellCommand::shell_specific([
        (ShellType::PowerShell, PWSH_COMMAND.to_string()),
        (ShellType::Bash, sh_command.clone()),
        (ShellType::Zsh, sh_command),
        (ShellType::Fish, fish_command),
    ]);

    // `sed`/`awk` are deliberately not declared as required executables: they are only
    // needed by the POSIX and fish variants, and declaring them would disable the chip on
    // Windows, where the PowerShell variant needs neither.
    ShellCommandGenerator::new(command, None)
}

/// Generator function that shows the current svn "branch".
/// Since svn uses directories for different branches and tags,
/// we take the latest directory of the working copy as the branch/tag name.
pub fn svn_branch_context() -> ShellCommandGenerator {
    const SH_COMMAND: &str = "basename $(svn info --show-item wc-root)";
    const PWSH_COMMAND: &str = "svn info --show-item wc-root | Split-Path -Leaf";
    let command = ShellCommand::shell_specific([
        (ShellType::PowerShell, PWSH_COMMAND.to_string()),
        (ShellType::Bash, SH_COMMAND.to_string()),
        (ShellType::Zsh, SH_COMMAND.to_string()),
        (ShellType::Fish, SH_COMMAND.to_string()),
    ]);

    ShellCommandGenerator::new(command, Some(vec!["svn".to_owned()]))
}

/// Generator function that shows the number of uncommitted svn files/directories.
pub fn svn_dirty_items() -> ShellCommandGenerator {
    const SH_COMMAND: &str = "count=$(svn status | wc -l) \
        && (( $count > 0 )) && echo $(( $count ))";
    const FISH_COMMAND: &str = "set count (svn status | wc -l) \
        && test $count -gt 0 && string trim $count";
    const PWSH_COMMAND: &str = "svn status | Measure-Object -line | \
        where {$_.Lines -gt 0 } | foreach { $_.Lines }";
    let command = ShellCommand::shell_specific([
        (ShellType::Bash, SH_COMMAND.to_string()),
        (ShellType::Zsh, SH_COMMAND.to_string()),
        (ShellType::Fish, FISH_COMMAND.to_string()),
        (ShellType::PowerShell, PWSH_COMMAND.to_string()),
    ]);
    ShellCommandGenerator::new(command, Some(vec!["svn".to_owned()]))
}

fn safe_git_powershell(cmd: &str) -> String {
    format!(
        "\
        $gitOptionalLocks = $env:GIT_OPTIONAL_LOCKS; \
        $env:GIT_OPTIONAL_LOCKS = 0; \
        try {{ \
            {cmd} \
        }} finally {{ \
            $success = $?; \
            $exitCode = $LASTEXITCODE; \
            $env:GIT_OPTIONAL_LOCKS = $gitOptionalLocks; \
            if ($exitCode -ne 0 -or -not $success) {{ \
                throw \
            }} \
        }}"
    )
}
