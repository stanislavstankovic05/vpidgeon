use dotenvy::*;
use ssh2::*;
use std::env;
use std::net;
use std::net::Ipv4Addr;
use std::net::TcpStream;
use std::path::Path;
use std::thread;

struct VMConnection {
    ip: String,
    name: String,
    sshkey: String,
}

pub fn create_server() -> std::result::Result<String, String> {
    let server_file = include_bytes!("../vm_server.py");
    let env_path = match crate::data::config_path("vm.env") {
        Ok(path) => path,
        Err(message) => {
            return Err(message);
        }
    };
    let env_file = match std::fs::read(&env_path) {
        Ok(bytes) => bytes,
        Err(err) => {
            return Err(String::from("Couldnt read vm.env: ") + err.to_string().as_str());
        }
    };

    let (message, vm_session) = vm_connect()?;

    vm_run(&vm_session, "pkill -f \"[v]m_server.py\"")?;

    vm_upload(&vm_session, "vm_server.py", server_file, 0o644)?;
    vm_upload(&vm_session, ".env", &env_file, 0o600)?;

    vm_run(
        &vm_session,
        "nohup python3 vm_server.py > server.log 2>&1 < /dev/null &",
    )?;

    let running = vm_run(&vm_session, "sleep 1; pgrep -f \"[v]m_server.py\"")?;
    if running != 0 {
        return Err(String::from("The server did not start, see server.log on the vm"));
    }
    Ok(String::from("Server started on the VM"))
}
pub fn vm_connect() -> std::result::Result<(String, ssh2::Session), String> {
    let filename = match crate::data::config_path(".env") {
        Ok(path) => path,
        Err(message) => {
            return Err(message);
        }
    };
    dotenvy::from_filename(filename);
    let vm_connection = VMConnection {
        ip: match env::var("VM_IP") {
            Ok(value) => value,
            Err(err) => return Err(String::from("VM_IP missing in .env")),
        },
        name: match env::var("VM_NAME") {
            Ok(value) => value,
            Err(err) => return Err(String::from("VM_NAME missing in .env")),
        },
        sshkey: match env::var("SSH_key") {
            Ok(value) => value,
            Err(err) => return Err(String::from("SSH_key missing in .env")),
        },
    };

    let tcp: TcpStream;
    let try_tcp = match TcpStream::connect(format!("{}:22", vm_connection.ip)) {
        Ok(stream) => tcp = stream,
        Err(err) => {
            return Err(String::from("Couldnt connect to the vm: ") + err.to_string().as_str());
        }
    };

    let mut vm_session = match ssh2::Session::new() {
        Ok(session) => session,
        Err(err) => {
            return Err(String::from("Couldnt start session: ") + err.to_string().as_str());
        }
    };
    vm_session.set_tcp_stream(tcp);
    match vm_session.handshake() {
        Ok(_) => {}
        Err(err) => {
            return Err(String::from("Handshake failed: ") + err.to_string().as_str());
        }
    }

    let connection_result = vm_session.userauth_pubkey_file(
        &vm_connection.name,
        None,
        Path::new(&vm_connection.sshkey),
        None,
    );
    match connection_result {
        Ok(_) => {
            if !vm_session.authenticated() {
                return Err(String::from("The vm refused the login"));
            }
        }
        Err(err) => {
            return Err(String::from("Couldnt login to the vm: ") + err.to_string().as_str());
        }
    }
    Ok((
        String::from("Connected to the VM as ") + vm_connection.name.as_str(),
        vm_session,
    ))
}

fn vm_upload(
    vm_session: &ssh2::Session,
    remote_name: &str,
    content: &[u8],
    mode: i32,
) -> std::result::Result<(), String> {
    let mut remote_file =
        match vm_session.scp_send(Path::new(remote_name), mode, content.len() as u64, None) {
            Ok(file) => file,
            Err(err) => {
                return Err(String::from("Couldnt upload ")
                    + remote_name
                    + ": "
                    + err.to_string().as_str());
            }
        };
    match std::io::Write::write_all(&mut remote_file, content) {
        Ok(_) => {}
        Err(err) => {
            return Err(String::from("Couldnt write ") + remote_name + ": " + err.to_string().as_str());
        }
    }
    let _ = remote_file.send_eof();
    let _ = remote_file.wait_eof();
    let _ = remote_file.close();
    let _ = remote_file.wait_close();
    Ok(())
}

fn vm_run(vm_session: &ssh2::Session, command: &str) -> std::result::Result<i32, String> {
    let mut channel = match vm_session.channel_session() {
        Ok(channel) => channel,
        Err(err) => {
            return Err(String::from("Couldnt open a channel: ") + err.to_string().as_str());
        }
    };
    match channel.exec(command) {
        Ok(_) => {}
        Err(err) => {
            return Err(String::from("Couldnt run the command: ") + err.to_string().as_str());
        }
    }
    let mut output = String::new();
    let _ = std::io::Read::read_to_string(&mut channel, &mut output);
    let _ = channel.wait_close();
    match channel.exit_status() {
        Ok(exit_code) => Ok(exit_code),
        Err(err) => Err(String::from("Couldnt read the exit code: ") + err.to_string().as_str()),
    }
}

pub fn vm_address(port: &str) -> std::result::Result<String, String> {
    let filename = match crate::data::config_path(".env") {
        Ok(path) => path,
        Err(message) => {
            return Err(message);
        }
    };
    dotenvy::from_filename(filename);
    let ip = match env::var("VM_IP") {
        Ok(value) => value,
        Err(err) => return Err(String::from("VM_IP missing in .env")),
    };
    Ok(ip + ":" + port)
}

pub fn write_vm_env(code: &str, port: &str, max_members: &str) -> std::result::Result<(), String> {
    let vm_env = String::from(include_str!("../vm_env.template"))
        .replace("CHANGE_ME", code)
        .replace("CHANGE_PORT", port)
        .replace("CHANGE_TIMEOUT", "100")
        .replace("CHANGE_MAX", max_members);
    let env_path = match crate::data::config_path("vm.env") {
        Ok(path) => path,
        Err(message) => {
            return Err(message);
        }
    };
    match std::fs::write(&env_path, vm_env) {
        Ok(_) => Ok(()),
        Err(err) => Err(String::from("Couldnt write vm.env: ") + err.to_string().as_str()),
    }
}

pub fn host_chat(
    port: &str,
    code: &str,
    psk: &str,
    max_members: &str,
) -> std::result::Result<(String, Vec<crate::data::Connection>), String> {
    let address = match vm_address(port) {
        Ok(address) => address,
        Err(message) => {
            return Err(message);
        }
    };
    match write_vm_env(code, port, max_members) {
        Ok(_) => {}
        Err(message) => {
            return Err(message);
        }
    }
    match create_server() {
        Ok(_) => crate::client::join_server(address.as_str(), code, psk),
        Err(message) => Err(message),
    }
}
