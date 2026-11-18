"""
OmniMouse - Cross-Device KVM Network Engine
Handles ultra-low latency (<2ms) TCP mouse/keyboard dispatch between computers.
Supports server (listener) and client (broadcaster) modes on port 15100.
"""

import socket
import threading
import time
import ctypes
from ctypes import wintypes

user32 = ctypes.windll.user32

MOUSEEVENTF_MOVE = 0x0001
MOUSEEVENTF_LEFTDOWN = 0x0002
MOUSEEVENTF_LEFTUP = 0x0004
MOUSEEVENTF_RIGHTDOWN = 0x0008
MOUSEEVENTF_RIGHTUP = 0x0010
MOUSEEVENTF_MIDDLEDOWN = 0x0020
MOUSEEVENTF_MIDDLEUP = 0x0040
MOUSEEVENTF_WHEEL = 0x0800
MOUSEEVENTF_HWHEEL = 0x01000

class KVMManager:
    def __init__(self, port=15100, on_toast_callback=None):
        self.port = port
        self.on_toast = on_toast_callback
        self.is_running = False
        self.server_sock = None
        self.active_client_sock = None
        self.active_remote_ip = None
        self.is_client_active = False
        self._server_thread = None

    def start_server(self):
        """Starts background TCP listener for incoming remote control packets."""
        if self.is_running:
            return
        self.is_running = True
        self._server_thread = threading.Thread(target=self._server_loop, daemon=True)
        self._server_thread.start()

    def stop(self):
        self.is_running = False
        if self.server_sock:
            try:
                self.server_sock.close()
            except Exception:
                pass
        if self.active_client_sock:
            try:
                self.active_client_sock.close()
            except Exception:
                pass

    def connect_to_remote(self, ip: str, on_success=None, on_fail=None):
        """Connects client to remote computer."""
        def worker():
            try:
                if self.active_client_sock:
                    try:
                        self.active_client_sock.close()
                    except Exception:
                        pass
                sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
                sock.settimeout(2.0)
                sock.connect((ip, self.port))
                sock.settimeout(None)
                self.active_client_sock = sock
                self.active_remote_ip = ip
                self.is_client_active = True
                if on_success:
                    on_success(ip)
            except Exception as e:
                self.is_client_active = False
                self.active_client_sock = None
                if on_fail:
                    on_fail(ip, str(e))

        threading.Thread(target=worker, daemon=True).start()

    def disconnect_remote(self):
        self.is_client_active = False
        if self.active_client_sock:
            try:
                self.active_client_sock.close()
            except Exception:
                pass
            self.active_client_sock = None
        self.active_remote_ip = None

    def send_mouse_packet(self, msg: str):
        """Dispatches mouse event to connected remote device."""
        if not self.is_client_active or not self.active_client_sock:
            return False
        try:
            payload = (msg + "\n").encode("utf-8")
            self.active_client_sock.sendall(payload)
            return True
        except Exception:
            self.disconnect_remote()
            if self.on_toast:
                self.on_toast("Remote Connection Lost", "Reverted to Local PC")
            return False

    def _server_loop(self):
        try:
            self.server_sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
            self.server_sock.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
            self.server_sock.bind(("0.0.0.0", self.port))
            self.server_sock.listen(2)
        except Exception as e:
            print(f"KVM server failed to bind port {self.port}: {e}")
            return

        while self.is_running:
            try:
                conn, addr = self.server_sock.accept()
                threading.Thread(target=self._handle_incoming_connection, args=(conn, addr), daemon=True).start()
            except Exception:
                break

    def _handle_incoming_connection(self, conn, addr):
        buffer = ""
        while self.is_running:
            try:
                data = conn.recv(1024)
                if not data:
                    break
                buffer += data.decode("utf-8", errors="ignore")
                while "\n" in buffer:
                    line, buffer = buffer.split("\n", 1)
                    line = line.strip()
                    if line:
                        self._dispatch_remote_input(line)
            except Exception:
                break
        try:
            conn.close()
        except Exception:
            pass

    def _dispatch_remote_input(self, cmd: str):
        """Simulates received input commands on local system."""
        parts = cmd.split(" ")
        action = parts[0]
        try:
            if action == "MOVE" and len(parts) >= 3:
                dx = int(parts[1])
                dy = int(parts[2])
                user32.mouse_event(MOUSEEVENTF_MOVE, dx, dy, 0, 0)
            elif action == "LDOWN":
                user32.mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0, 0)
            elif action == "LUP":
                user32.mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, 0)
            elif action == "RDOWN":
                user32.mouse_event(MOUSEEVENTF_RIGHTDOWN, 0, 0, 0, 0)
            elif action == "RUP":
                user32.mouse_event(MOUSEEVENTF_RIGHTUP, 0, 0, 0, 0)
            elif action == "MDOWN":
                user32.mouse_event(MOUSEEVENTF_MIDDLEDOWN, 0, 0, 0, 0)
            elif action == "MUP":
                user32.mouse_event(MOUSEEVENTF_MIDDLEUP, 0, 0, 0, 0)
            elif action == "WHEEL" and len(parts) >= 2:
                delta = int(parts[1])
                user32.mouse_event(MOUSEEVENTF_WHEEL, 0, 0, delta, 0)
        except Exception:
            pass
