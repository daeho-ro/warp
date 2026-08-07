use std::sync::Arc;

use crate::context_chips::context_chip::GeneratorContext;
use crate::terminal::model::block::BlockMetadata;
use crate::terminal::model::session::command_executor::testing::TestCommandExecutor;
use crate::terminal::model::session::{BootstrapSessionType, Session, SessionInfo};
use crate::terminal::shell::ShellType;

#[test]
fn test_working_directory() {
    let session = Session::test();
    // SessionInfo forces the home directory in tests.
    let home_dir = session.home_dir().expect("Home dir is set in tests");

    let block_in_cwd = BlockMetadata::new(Some(session.id()), Some(format!("{home_dir}/projects")));

    assert_eq!(
        super::working_directory(&GeneratorContext {
            active_block_metadata: &block_in_cwd,
            active_session: Some(&session),
            current_environment: &Default::default(),
        })
        .as_ref()
        .and_then(|v| v.as_text()),
        Some("~/projects")
    );

    let block_outside_cwd = BlockMetadata::new(Some(session.id()), Some("/etc".to_string()));

    assert_eq!(
        super::working_directory(&GeneratorContext {
            active_block_metadata: &block_outside_cwd,
            active_session: Some(&session),
            current_environment: &Default::default(),
        })
        .as_ref()
        .and_then(|v| v.as_text()),
        Some("/etc")
    );
}

#[test]
fn test_remote_sessions() {
    let local_session = Session::test();
    let remote_session = Session::new(
        SessionInfo::new_for_test()
            .with_session_type(BootstrapSessionType::WarpifiedRemote)
            .with_hostname("remote-host".to_string())
            .with_user("remote-user".to_string()),
        Arc::new(TestCommandExecutor {}),
    );

    let local_ctx = GeneratorContext {
        active_block_metadata: &BlockMetadata::new(Some(local_session.id()), None),
        active_session: Some(&local_session),
        current_environment: &Default::default(),
    };

    let remote_ctx = GeneratorContext {
        active_block_metadata: &BlockMetadata::new(Some(remote_session.id()), None),
        active_session: Some(&remote_session),
        current_environment: &Default::default(),
    };

    // The Username and Hostname chips are always present.
    assert_eq!(
        super::username(&local_ctx)
            .as_ref()
            .and_then(|v| v.as_text()),
        Some("local:user")
    );
    assert_eq!(
        super::username(&remote_ctx)
            .as_ref()
            .and_then(|v| v.as_text()),
        Some("remote-user")
    );
    assert_eq!(
        super::hostname(&local_ctx)
            .as_ref()
            .and_then(|v| v.as_text()),
        Some("local:host")
    );
    assert_eq!(
        super::hostname(&remote_ctx)
            .as_ref()
            .and_then(|v| v.as_text()),
        Some("remote-host")
    );

    // The SSH chip is only shown for remote sessions.
    assert_eq!(super::ssh_session(&local_ctx), None);
    assert_eq!(
        super::ssh_session(&remote_ctx)
            .as_ref()
            .and_then(|v| v.as_text()),
        Some("remote-user@remote-host")
    );
}

#[test]
fn test_node_version() {
    use crate::context_chips::context_chip::Environment;
    use crate::terminal::model::block::BlockMetadata;
    use crate::terminal::model::session::Session;

    let session = Session::test();
    let block_metadata = BlockMetadata::new(Some(session.id()), None);

    // Test with no node version
    let environment_no_node = Environment::default();
    let ctx_no_node = GeneratorContext {
        active_block_metadata: &block_metadata,
        active_session: Some(&session),
        current_environment: &environment_no_node,
    };
    assert_eq!(super::node_version(&ctx_no_node), None);

    // Test with node version - create environment with node version
    let environment_with_node = Environment::new(
        None,                        // virtual_env
        None,                        // conda_env
        Some("v18.0.0".to_string()), // node_version
    );
    let ctx_with_node = GeneratorContext {
        active_block_metadata: &block_metadata,
        active_session: Some(&session),
        current_environment: &environment_with_node,
    };
    assert_eq!(
        super::node_version(&ctx_with_node)
            .as_ref()
            .and_then(|v| v.as_text()),
        Some("v18.0.0")
    );
}

#[test]
fn test_aws_profile_falls_back_to_default() {
    use crate::context_chips::context_chip::Environment;

    let session = Session::test();
    let block_metadata = BlockMetadata::new(Some(session.id()), None);

    // With neither AWS_PROFILE nor AWS_DEFAULT_PROFILE set, the shell reports nothing and the
    // chip shows `default` — the profile the AWS SDKs actually use in that state.
    let no_profile = Environment::default();
    assert_eq!(
        super::aws_profile(&GeneratorContext {
            active_block_metadata: &block_metadata,
            active_session: Some(&session),
            current_environment: &no_profile,
        })
        .as_ref()
        .and_then(|v| v.as_text()),
        Some("default")
    );

    let with_profile = Environment::default().with_aws_profile("prod");
    assert_eq!(
        super::aws_profile(&GeneratorContext {
            active_block_metadata: &block_metadata,
            active_session: Some(&session),
            current_environment: &with_profile,
        })
        .as_ref()
        .and_then(|v| v.as_text()),
        Some("prod")
    );
}

#[test]
fn test_aws_profiles_list_is_defined_for_every_shell_and_stays_on_one_line() {
    let generator = super::aws_profiles_list();

    for shell in [
        ShellType::Bash,
        ShellType::Zsh,
        ShellType::Fish,
        ShellType::PowerShell,
    ] {
        let command = generator
            .command()
            .for_shell(shell)
            .unwrap_or_else(|| panic!("aws_profiles_list should support {shell:?}"));

        // In-band generator commands are written to the pty as a single single-quoted
        // argument to `warp_run_generator_command`, so an embedded newline would reach the
        // shell as a keypress in the middle of the command.
        assert!(
            !command.contains('\n'),
            "the {shell:?} profile-list command must stay on one line, got: {command}"
        );
    }
}

#[test]
fn test_aws_profiles_list_reads_config_files_through_stdin() {
    let generator = super::aws_profiles_list();

    for shell in [ShellType::Bash, ShellType::Zsh, ShellType::Fish] {
        let command = generator.command().for_shell(shell).expect("command");

        // `sed 'script' -- "$path"` is not a portable guard against a path beginning with
        // `-`: BSD sed (macOS) stops option parsing at the positional script, so it treats
        // the `--` as a file operand and fails with "sed: --: No such file or directory".
        // Redirecting from the file never treats the path as an operand at all.
        assert!(
            !command.contains(" -- "),
            "the {shell:?} command must not rely on sed's `--`, got: {command}"
        );
        assert_eq!(
            command.matches(" < ").count(),
            2,
            "the {shell:?} command should read both AWS config files via stdin, got: {command}"
        );
    }

    // PowerShell parses the files itself, since `sed`/`awk` are not available on Windows.
    let pwsh = generator
        .command()
        .for_shell(ShellType::PowerShell)
        .expect("command");
    assert!(
        !pwsh.contains("sed"),
        "PowerShell must not shell out to sed"
    );
    assert!(
        pwsh.contains("-LiteralPath"),
        "PowerShell should use -LiteralPath so `[`/`]` in paths are not treated as wildcards"
    );
}
