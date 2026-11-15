//! Makes `MaterialMic-Setup.exe`: the setup program with the receiver appended to it (the way
//! `materialmic::setup` finds it again). Usage: `pack_setup <setup.exe> <receiver.exe> <output.exe>`.

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() != 3 {
        eprintln!("usage: pack_setup <setup.exe> <receiver.exe> <output.exe>");
        std::process::exit(2);
    }
    let setup = std::fs::read(&args[0]).expect("read the setup program");
    let receiver = std::fs::read(&args[1]).expect("read the receiver");
    let out = materialmic::setup::join_payload(&setup, &receiver);
    std::fs::write(&args[2], &out).expect("write the output");
    println!("wrote {} ({} bytes)", args[2], out.len());
}
