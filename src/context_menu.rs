//! Entry "Check with AYMS Hash Checker" in the Explorer right-click menu.
//!
//! The entry is registered for the current user only
//! (`HKEY_CURRENT_USER\Software\Classes\*\shell`), so no administrator rights
//! are needed and other users are not affected.

use std::io;

use winreg::RegKey;
use winreg::enums::HKEY_CURRENT_USER;

const SHELL_KEY_PATH: &str = r"Software\Classes\*\shell\AYMSHashChecker";
const COMMAND_KEY_NAME: &str = "command";

/// Returns `true` if the context menu entry exists.
pub fn is_registered() -> bool {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(SHELL_KEY_PATH)
        .is_ok()
}

/// Creates or updates the entry so it starts the currently running
/// executable with the clicked file as argument.
pub fn register(menu_text: &str) -> io::Result<()> {
    let executable = std::env::current_exe()?;
    let executable = executable.display().to_string();

    let current_user = RegKey::predef(HKEY_CURRENT_USER);
    let (shell_key, _) = current_user.create_subkey(SHELL_KEY_PATH)?;
    shell_key.set_value("", &menu_text)?;
    shell_key.set_value("Icon", &format!("\"{executable}\",0"))?;

    let (command_key, _) = shell_key.create_subkey(COMMAND_KEY_NAME)?;
    command_key.set_value("", &format!("\"{executable}\" \"%1\""))?;
    Ok(())
}

/// Removes the entry. Succeeds if it did not exist.
pub fn unregister() -> io::Result<()> {
    match RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(SHELL_KEY_PATH) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}
