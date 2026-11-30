//! Lists audio devices the way SoundPad sees them.
//! `cargo run -p soundpad-audio --example devices`
fn main() {
    let list = soundpad_audio::list_devices();
    println!("Microfones:");
    for d in &list.inputs {
        let tag = if d.is_cable_return {
            "  (retorno do cabo: não use como mic)"
        } else {
            ""
        };
        println!(
            "  {} {}{}",
            if d.is_default { "*" } else { " " },
            d.name,
            tag
        );
    }
    println!("Saídas:");
    for d in &list.outputs {
        let tag = if d.is_virtual_cable {
            "  <- cabo virtual"
        } else {
            ""
        };
        println!(
            "  {} {}{}",
            if d.is_default { "*" } else { " " },
            d.name,
            tag
        );
    }
    match list.virtual_cable() {
        Some(c) => println!("\nCabo virtual encontrado: {}", c.name),
        None => println!("\nNenhum cabo virtual encontrado. Instale o VB-Audio Virtual Cable."),
    }
}
