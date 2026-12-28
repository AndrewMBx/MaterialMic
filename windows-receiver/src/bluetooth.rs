//! The Bluetooth door: an RFCOMM service a phone already bonded with this computer connects to. What
//! comes through it is the same control channel as over the network (see `docs/PROTOCOL.md`), so a
//! connection is handed to the server as any other stream socket: the standard library's `TcpStream`
//! only calls `recv`, `send` and `shutdown` on it, which every Winsock stream socket has.

use crate::server::Server;
use std::net::TcpStream;
use std::os::windows::io::FromRawSocket;
use std::sync::Arc;
use std::time::Duration;
use windows_sys::core::GUID;
use windows_sys::Win32::Devices::Bluetooth::{AF_BTH, BTHPROTO_RFCOMM, NS_BTH, SOCKADDR_BTH};
use windows_sys::Win32::Networking::WinSock::{
    accept, bind, closesocket, getsockname, listen, socket, WSAGetLastError, WSASetServiceW, WSAStartup, CSADDR_INFO, INVALID_SOCKET,
    RNRSERVICE_REGISTER, SOCKADDR, SOCKET, SOCKET_ADDRESS, SOCK_STREAM, WSADATA, WSAQUERYSETW,
};

/// The service the phone looks for.
const SERVICE: GUID = GUID::from_u128(0xb17d2dd0_d981_4109_923a_c72238214b71);
/// "Any channel": Windows picks a free one, and the phone learns it from the service's record.
const ANY_CHANNEL: u32 = u32::MAX;
/// How long to wait before trying again when there is no radio (or it is off).
const RETRY: Duration = Duration::from_secs(30);

/// Listens for phones over Bluetooth for as long as the program runs, when this computer has it.
pub fn serve(server: Arc<Server>) {
    std::thread::spawn(move || {
        let mut told = false;
        loop {
            match open() {
                Ok(listener) => {
                    crate::store::connection_log("Bluetooth: waiting for phones.");
                    accept_all(&server, listener);
                    // SAFETY: the socket is ours and is not used again.
                    unsafe { closesocket(listener) };
                    told = false;
                }
                Err(why) => {
                    if !told {
                        told = true;
                        crate::store::connection_log(&format!("Bluetooth is not available: {why}."));
                    }
                }
            }
            std::thread::sleep(RETRY);
        }
    });
}

fn failed(what: &str) -> String {
    // SAFETY: reads this thread's last socket error.
    format!("{what} failed ({})", unsafe { WSAGetLastError() })
}

/// A listening RFCOMM socket, announced to the phones.
fn open() -> Result<SOCKET, String> {
    // SAFETY: every pointer handed to Winsock below points at a local that outlives the call, with its
    // own size; the socket is closed on every path that does not return it.
    unsafe {
        let mut data: WSADATA = std::mem::zeroed();
        if WSAStartup(0x0202, &mut data) != 0 {
            return Err("Winsock did not start".into());
        }
        let s = socket(i32::from(AF_BTH), SOCK_STREAM, BTHPROTO_RFCOMM as i32);
        if s == INVALID_SOCKET {
            return Err(failed("socket"));
        }
        let mut address = SOCKADDR_BTH { addressFamily: AF_BTH, btAddr: 0, serviceClassId: GUID::from_u128(0), port: ANY_CHANNEL };
        let mut length = std::mem::size_of::<SOCKADDR_BTH>() as i32;
        let pointer = std::ptr::addr_of_mut!(address).cast::<SOCKADDR>();
        if bind(s, pointer, length) != 0 || getsockname(s, pointer, &mut length) != 0 || listen(s, 4) != 0 {
            let why = failed("opening the channel");
            closesocket(s);
            return Err(why);
        }
        let mut name: Vec<u16> = "MaterialMic\0".encode_utf16().collect();
        let mut class = SERVICE;
        let mut info: CSADDR_INFO = std::mem::zeroed();
        info.LocalAddr = SOCKET_ADDRESS { lpSockaddr: pointer, iSockaddrLength: length };
        info.iSocketType = SOCK_STREAM;
        info.iProtocol = BTHPROTO_RFCOMM as i32;
        let mut set: WSAQUERYSETW = std::mem::zeroed();
        set.dwSize = std::mem::size_of::<WSAQUERYSETW>() as u32;
        set.lpszServiceInstanceName = name.as_mut_ptr();
        set.lpServiceClassId = &mut class;
        set.dwNameSpace = NS_BTH;
        set.dwNumberOfCsAddrs = 1;
        set.lpcsaBuffer = &mut info;
        // The record goes away by itself when the socket is closed or the program ends.
        if WSASetServiceW(&set, RNRSERVICE_REGISTER, 0) != 0 {
            let why = failed("announcing the service");
            closesocket(s);
            return Err(why);
        }
        Ok(s)
    }
}

/// Serves each phone that arrives, until the radio stops answering.
fn accept_all(server: &Arc<Server>, listener: SOCKET) {
    loop {
        // SAFETY: a listening socket of ours; the peer's address is not asked for.
        let s = unsafe { accept(listener, std::ptr::null_mut(), std::ptr::null_mut()) };
        if s == INVALID_SOCKET {
            return;
        }
        // SAFETY: a new stream socket that nothing else owns: the `TcpStream` closes it.
        let conn = unsafe { TcpStream::from_raw_socket(s as _) };
        let server = server.clone();
        std::thread::spawn(move || {
            if let Err(e) = server.handle(conn) {
                crate::store::connection_log(&format!("Connection over Bluetooth ended: {e:#}"));
            }
        });
    }
}
