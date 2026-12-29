//! `cwk role`: the roles of a board and their prompts. What agents ask about roles is
//! answered in `ipc.rs`.

use cwk_application::library::{Library, Prompt};
use cwk_domain::failure::Result;
use cwk_domain::names::RoleName;
use cwk_presenters::{role, theme};

use crate::acting;
use crate::arguments::Arguments;
use crate::console::Console;
use crate::prompt_writer::PromptWriter;

/// Carry out one of the commands about roles.
pub fn run(console: &Console, command: &str, arguments: &Arguments) -> Result<()> {
    let library = Library { root: &arguments.board };
    if command == "role list" {
        let roles = library.roles_with_sources()?;
        let checks = library.check_roles(roles.values().map(|(role, _)| role))?;
        console.print(&role::as_table(roles.values(), &checks));
        return Ok(());
    }
    if command == "role install" {
        let name = arguments.text("id").map(RoleName::new).transpose()?;
        let installation = acting::actions(arguments)?.install_roles(
            arguments.needed("from")?,
            arguments.text("folder"),
            name.as_ref(),
            arguments.has("replace"),
        )?;
        console.print_lines(role::as_installed(&installation));
        return Ok(());
    }
    let name = RoleName::new(arguments.needed("id")?)?;
    let declared = library.role(&name)?;
    if command == "role check" {
        let warnings = library.check_role(&declared)?;
        let checked = if warnings.is_empty() {
            format!("{name}: all that its file names exists")
        } else {
            format!("{name}: can be used")
        };
        console.print_lines(warnings.iter().map(|text| theme::warning(text)).collect());
        console.print_line(theme::success(&checked));
        return Ok(());
    }
    crate::unpack(console)?;
    let prompt = PromptWriter { root: &arguments.board }.role_prompt(&declared)?;
    print_prompt(console, &format!("Prompt of {name}"), &prompt, arguments);
    Ok(())
}

/// Print a prompt in a frame, or as it is with `--raw`.
pub fn print_prompt(
    console: &Console,
    title: &str,
    prompt: &Prompt,
    arguments: &Arguments,
) {
    if arguments.has("raw") {
        console.print_raw(&prompt.text);
    } else {
        console.print(&role::as_prompt(title, &prompt.text, &prompt.source));
    }
}
