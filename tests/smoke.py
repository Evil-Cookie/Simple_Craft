"""Opt-in test of two installed binaries with a synthetic Minecraft Java server."""
import json
import socket
import socketserver
import subprocess
import sys
import threading
import time
from contextlib import contextmanager
from urllib.error import HTTPError
from urllib.request import Request, urlopen

LOCAL = "127.0.0.1"
STATUS = b'{"version":{"name":"test","protocol":763},"players":{"max":8,"online":0},"description":{"text":"Test"}}'
RESPONSE = bytes([len(STATUS) + 2, 0, len(STATUS)]) + STATUS


def request(port):
    return b"\x10\0\xfb\x05\x09localhost" + port.to_bytes(2, "big") + b"\1\1\0"


class Game(socketserver.StreamRequestHandler):
    def handle(self):
        self.connection.settimeout(8)
        packet = self.rfile.read(19)
        if packet == request(self.server.server_address[1]):
            self.wfile.write(RESPONSE)
            # Continue a live connection until the host revokes the invite.
            while data := self.rfile.read(4):
                self.wfile.write(data)


class Panel:
    def __init__(self, process):
        self.origin, self.token = process.stdout.readline().strip().split("/#")
        self.feed = self.send("events")

    def send(self, action, **data):
        headers = {"Content-Type": "application/json", "Origin": self.origin,
                   "X-Simlecraft": self.token}
        body = json.dumps(dict(action=action, **data)).encode()
        return urlopen(Request(self.origin + "/api", body, headers), timeout=10)

    def wait(self, state, peers=None):
        deadline = time.monotonic() + 30
        while time.monotonic() < deadline:
            value = json.loads(self.feed.readline())
            if value["state"] == state and (peers is None or len(value["routes"]) == peers):
                return value
            if value["state"] == "error":
                raise RuntimeError(value["message"])
        raise TimeoutError(state)


@contextmanager
def panel():
    with subprocess.Popen([sys.argv[1], "--no-browser"], stdout=subprocess.PIPE,
                          text=True) as process:
        try:
            ui = Panel(process)
            yield ui
            ui.send("quit").close()
            ui.feed.close()
            assert process.wait(timeout=5) == 0
        finally:
            if process.poll() is None:
                process.terminate()


def main():
    with (socketserver.ThreadingTCPServer((LOCAL, 0), Game) as server,
          panel() as host, panel() as guest, panel() as other):
        threading.Thread(target=server.serve_forever, daemon=True).start()
        port = server.server_address[1]
        token = host.token
        host.token = "wrong"
        try:
            host.send("stop")
            raise AssertionError("invalid API token accepted")
        except HTTPError as error:
            assert error.code == 403
        host.token = token
        host.send("host", port=port).close()
        invite = host.wait("host")["invite"]
        guest.send("join", code=invite).close()
        address = guest.wait("join")["address"]
        host.wait("host", 1)
        other.send("join", code=invite).close()
        second = other.wait("join")["address"]
        print("Two peers:", host.wait("host", 2)["routes"])
        with socket.create_connection((LOCAL, int(second.split(":")[1])), 8) as client:
            client.sendall(request(port))
            with client.makefile("rb") as stream:
                assert stream.read(len(RESPONSE)) == RESPONSE
        other.send("stop").close()
        host.wait("host", 1)
        with socket.create_connection((LOCAL, int(address.split(":")[1])), 8) as client:
            client.sendall(request(port))
            with client.makefile("rb") as stream:
                assert stream.read(len(RESPONSE)) == RESPONSE
                for _ in range(10):
                    client.sendall(b"PING")
                    assert stream.read(4) == b"PING"
                host.send("stop").close()
                host.wait("idle")
                assert not stream.read(1)
        guest.wait("error")
        server.shutdown()
        print("OK: local API, host, relay invitation, join, status, echo and revocation")


if __name__ == "__main__":
    main()
