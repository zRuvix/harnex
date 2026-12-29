"""Run with Python 3, then open the printed local URL."""

import json
import re
import secrets
from decimal import Decimal, InvalidOperation
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.error import HTTPError, URLError
from urllib.parse import quote
from urllib.request import HTTPRedirectHandler, Request, build_opener

API = "https://api.daytona.com/sandboxes"
DASHBOARD = "https://app.daytona.com/dashboard/sandboxes/"

PAGE = """<!doctype html>
<html lang="en">
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Daytona Sandbox Creator</title>
<style nonce="__NONCE__">
  * { box-sizing: border-box; }
  body { margin: 0; background: #f2f4ef; color: #182820; font: 16px/1.5 system-ui, sans-serif; }
  main { max-width: 700px; margin: 6vh auto; padding: 0 20px 24px; }
  h1 { font-size: clamp(1.8rem, 5vw, 2.6rem); letter-spacing: -.045em; margin: 0; }
  p { margin: .35rem 0 1.25rem; color: #48594f; }
  form { background: white; border: 1px solid #cbd6ce; border-radius: 12px; padding: clamp(18px, 4vw, 28px); }
  fieldset { border: 0; padding: 0; margin: 1.2rem 0 0; min-width: 0; }
  legend { padding: 0; margin-bottom: .55rem; font-weight: 700; }
  .grid { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: .8rem; }
  label { display: block; font-size: .9rem; font-weight: 650; }
  input { width: 100%; margin-top: .25rem; padding: .6rem; border: 1px solid #9faea4;
          border-radius: 6px; font: inherit; color: inherit; background: white; }
  small { display: block; margin-top: .3rem; color: #48594f; font-weight: 400; }
  :focus-visible { outline: 3px solid #2c7959; outline-offset: 2px; }
  button { margin-top: 1.3rem; padding: .65rem 1rem; border: 0; border-radius: 7px;
           font: inherit; font-weight: 700; color: white; background: #174f39; cursor: pointer; }
  button:disabled { opacity: .65; cursor: wait; }
  #result { margin-top: 1rem; overflow-wrap: anywhere; white-space: pre-wrap; }
  #result[data-error] { color: #a12121; }
  a { color: #174f39; }
  @media (max-width: 480px) { .grid { grid-template-columns: 1fr; } }
</style>
<main>
  <h1>Daytona Sandbox Creator</h1>
  <p>Launch a Linux VM with the resources and lifetime you choose.</p>
  <form id="creator" method="post" autocomplete="off">
    <label>Daytona project API key
      <input type="password" name="key" required autocomplete="off" spellcheck="false" maxlength="512" aria-describedby="key-help">
    </label>
    <small id="key-help">Use a project key with sandbox write access. The app sends it to Daytona and never saves it.</small>
    <fieldset>
      <legend>Resources</legend>
      <div class="grid">
        <label>CPU cores <input type="number" name="cores" value="0.5" min="0.5" max="64" step="0.5" required></label>
        <label>RAM (GiB) <input type="number" name="ram" value="1" min="0.0009765625" step="any" required></label>
        <label>Disk (GiB) <input type="number" name="disk" value="4" min="0.0009765625" step="any" required></label>
        <label>Lifetime (minutes)
          <input type="number" name="lifetime" value="60" min="1" step="1" required>
          <small>Daytona deletes the VM and its files when this ends.</small>
        </label>
      </div>
    </fieldset>
    <fieldset>
      <legend>Optional settings</legend>
      <div class="grid">
        <label>Sandbox name <input name="name" placeholder="Auto-generated" maxlength="128"></label>
        <label>Region ID <input name="region" placeholder="Project default" maxlength="128"></label>
        <label>Image name or ID <input name="image" placeholder="Daytona base image" maxlength="512"></label>
      </div>
    </fieldset>
    <button type="submit">Create sandbox</button>
    <div id="result" role="status" aria-live="polite" hidden></div>
  </form>
</main>
<script nonce="__NONCE__">
  const form = document.querySelector('#creator');
  const button = form.querySelector('button');
  const result = document.querySelector('#result');
  let requestId = crypto.randomUUID();

  form.addEventListener('input', (event) => {
    if (event.target.name !== 'key') requestId = crypto.randomUUID();
  });
  form.addEventListener('submit', async (event) => {
    event.preventDefault();
    if (button.disabled) return;
    button.disabled = true;
    result.hidden = false;
    result.removeAttribute('data-error');
    result.textContent = 'Submitting to Daytona…';
    try {
      const fields = Object.fromEntries(new FormData(form));
      const response = await fetch(location.pathname + '/create', {
        method: 'POST',
        headers: {'Content-Type': 'application/json'},
        body: JSON.stringify({...fields, request_id: requestId}),
      });
      const data = await response.json();
      if (!response.ok) throw new Error(data.error || 'The request failed.');
      result.textContent = 'Daytona accepted ' + (data.name || data.id) + ' · ' + (data.status || 'pending');
      result.append(document.createElement('br'));
      const link = document.createElement('a');
      link.href = data.dashboard_url;
      link.target = '_blank';
      link.rel = 'noopener noreferrer';
      link.textContent = 'Open sandbox dashboard';
      result.append(link);
      form.elements.key.value = '';
      requestId = crypto.randomUUID();
    } catch (error) {
      result.setAttribute('data-error', '');
      result.textContent = error.message;
    } finally {
      button.disabled = false;
    }
  });
</script>
</html>
"""


class NoRedirects(HTTPRedirectHandler):
    def redirect_request(self, request, response, code, message, headers, new_url):
        return None


def sandbox_specs(fields):
    cores = Decimal(fields["cores"])
    ram = Decimal(fields["ram"]) * 1024
    disk = Decimal(fields["disk"]) * 1024
    lifetime = int(fields["lifetime"])
    if not cores.is_finite() or not Decimal("0.5") <= cores <= 64 or cores % Decimal("0.5"):
        raise ValueError("CPU must be 0.5 to 64 cores in half-core increments.")
    for size, label in ((ram, "RAM"), (disk, "Disk")):
        if not size.is_finite() or not 1 <= size <= 2147483647 or size != size.to_integral_value():
            raise ValueError(f"{label} must convert to a positive whole number of MiB.")
    if not 1 <= lifetime <= 2147483647 // 60:
        raise ValueError("Enter a valid lifetime in whole minutes.")
    if not re.fullmatch(r"[a-f0-9-]{36}", fields["request_id"]):
        raise ValueError("Reload the form to get a new request ID.")

    specs = {
        "cpu": float(cores),
        "cores_max": float(cores),
        "memory_mib": int(ram),
        "memory_max_mib": int(ram),
        "disk_mib": int(disk),
        "disk_max_mib": int(disk),
        "lifecycle_policy": {"timeout_seconds": lifetime * 60},
        "idempotency_key": fields["request_id"],
        "persistent": False,
    }
    for field, attribute in (("name", "name"), ("region", "region_id"), ("image", "image")):
        value = fields.get(field, "").strip()
        if value:
            specs[attribute] = value
    return specs


def create_sandbox(key, specs):
    request = Request(
        API,
        data=json.dumps(specs).encode("utf-8"),
        headers={"Authorization": f"Bearer {key}", "Content-Type": "application/json"},
    )
    with build_opener(NoRedirects()).open(request, timeout=30) as response:
        sandbox = json.load(response)
    sandbox_id = sandbox["id"]
    return {
        "id": sandbox_id,
        "name": sandbox.get("name"),
        "status": sandbox.get("status"),
        "dashboard_url": DASHBOARD + quote(sandbox_id, safe=""),
    }


def daytona_error(response, key):
    message = f"Daytona returned HTTP {response.code}."
    try:
        with response:
            body = json.loads(response.read(16384))
    except (ValueError, OSError):
        return message
    if not isinstance(body, dict):
        return message
    for field in ("message", "detail", "error", "title"):
        detail = body.get(field)
        if isinstance(detail, dict):
            detail = detail.get("message")
        if isinstance(detail, str) and detail:
            return message + " " + detail.replace(key, "[redacted]")[:1200]
    return message


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *_args):
        pass

    def respond(self, status, content, content_type="application/json; charset=utf-8", policy="default-src 'none'"):
        body = content.encode("utf-8")
        self.send_response(status)
        self.send_header("Content-Type", content_type)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        self.send_header("Referrer-Policy", "no-referrer")
        self.send_header("X-Content-Type-Options", "nosniff")
        self.send_header("Content-Security-Policy", policy + "; frame-ancestors 'none'; base-uri 'none'; form-action 'self'")
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        if self.path != self.server.form_path or self.headers.get("Host") != self.server.host:
            return self.respond(404, json.dumps({"error": "Form not found."}))
        nonce = secrets.token_urlsafe(18)
        policy = f"default-src 'none'; script-src 'nonce-{nonce}'; style-src 'nonce-{nonce}'; connect-src 'self'"
        self.respond(200, PAGE.replace("__NONCE__", nonce), "text/html; charset=utf-8", policy)

    def do_POST(self):
        if (self.path != self.server.form_path + "/create"
                or self.headers.get("Host") != self.server.host
                or self.headers.get("Origin") != self.server.origin):
            return self.respond(403, json.dumps({"error": "Open the form URL printed in the terminal."}))
        try:
            size = int(self.headers.get("Content-Length", "0"))
            if not 0 < size <= 8192 or self.headers.get_content_type() != "application/json":
                raise ValueError("Invalid form request.")
            fields = json.loads(self.rfile.read(size))
            if not isinstance(fields, dict) or not all(isinstance(value, str) for value in fields.values()):
                raise ValueError("Invalid form values.")
            key = fields.get("key", "").strip()
            if not re.fullmatch(r"[\x21-\x7e]{1,512}", key):
                raise ValueError("Enter a Daytona project API key.")
            specs = sandbox_specs(fields)
        except (KeyError, ValueError, InvalidOperation) as error:
            detail = str(error) if type(error) is ValueError else "Check the resource and lifetime values."
            return self.respond(400, json.dumps({"error": detail}))
        try:
            sandbox = create_sandbox(key, specs)
        except HTTPError as error:
            return self.respond(502, json.dumps({"error": daytona_error(error, key)}))
        except (URLError, OSError, ValueError, KeyError, TypeError):
            detail = "No confirmation from Daytona. Retry with the same settings to avoid creating a duplicate."
            return self.respond(502, json.dumps({"error": detail}))
        self.respond(201, json.dumps(sandbox))


if __name__ == "__main__":
    with ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server:
        server.form_path = "/" + secrets.token_urlsafe(18)
        server.host = f"127.0.0.1:{server.server_port}"
        server.origin = f"http://{server.host}"
        print(f"Open {server.origin}{server.form_path}", flush=True)
        try:
            server.serve_forever()
        except KeyboardInterrupt:
            pass

