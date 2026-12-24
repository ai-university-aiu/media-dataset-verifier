# Import the standard tools - Purpose: No extra software is needed
import base64, hashlib, hmac, json, pathlib, urllib.error, urllib.request
# Import the date formatter - Purpose: Azure signs the date
from email.utils import formatdate

# Name the bucket or container - Purpose: Unique to this tool
NAME = "media-dataset-verifier-test"
# Name the published development key of the Azure look-alike - Purpose: It is public and is not a secret
KEY = base64.b64decode("Eby8vdM02xNOcqFlqUwJPLlmEtlCDXJ1OUzFT50uSRZ6IFsuFq2UVErCz4I6tq/K1SZFPTOtr/KBHBeksoGMGw==")
# Locate the tiny media files - Purpose: The same files the other tests use
MEDIA = pathlib.Path(__file__).resolve().parent.parent / "media"
# List the objects to store - Purpose: A healthy sound, a healthy picture and a misnamed file
OBJECTS = {"set/speech/a.wav": (MEDIA / "tone.wav").read_bytes(), "set/pictures/b.png": (MEDIA / "still.png").read_bytes(), "set/pictures/c.jpg": (MEDIA / "still.png").read_bytes()}
# Add the contract - Purpose: It is read from the cloud too
OBJECTS["contract.toml"] = b'schema_version="1"\n[[rules]]\nname="a"\nmodality="audio"\nsample_rates_hertz=[16000]\n[[rules]]\nname="i"\nmodality="image"\n'


# Define a function that sends one request - Purpose: An existing bucket or container is not an error
def send(method, url, body=b"", headers=None):
    # Try the request - Purpose: Report failures other than conflict
    try:
        # Send it - Purpose: Local hosts only
        urllib.request.urlopen(urllib.request.Request(url, data=body, method=method, headers=headers or {}), timeout=20).read()
    # Catch an error answer - Purpose: Already present is fine
    except urllib.error.HTTPError as error:
        # Raise anything else - Purpose: Stop on real failures
        if error.code != 409:
            # Pass it on - Purpose: Visible to the test
            raise


# Define a function that sends a signed Azure request - Purpose: The look-alike checks the signature
def azure(path, query, body, extra):
    # Build the service headers - Purpose: Date and version are signed
    headers = {"x-ms-date": formatdate(usegmt=True), "x-ms-version": "2021-08-06", **extra}
    # Build the signed header lines - Purpose: Sorted names
    lines = "".join(f"{name}:{headers[name]}\n" for name in sorted(headers) if name.startswith("x-ms-"))
    # Build the resource text - Purpose: The account appears twice for the look-alike
    resource = f"/devstoreaccount1/devstoreaccount1/{path}" + "".join(f"\n{key}:{value}" for key, value in query.items())
    # Build the text to sign - Purpose: The fixed field order of the shared key scheme
    text = f"PUT\n\n\n{len(body) or ''}\n\napplication/octet-stream\n\n\n\n\n\n\n{lines}{resource}"
    # Sign it - Purpose: Keyed hash
    signature = base64.b64encode(hmac.new(KEY, text.encode(), hashlib.sha256).digest()).decode()
    # Complete the headers - Purpose: Type and proof
    headers.update({"Content-Type": "application/octet-stream", "Authorization": f"SharedKey devstoreaccount1:{signature}"})
    # Build the query text - Purpose: Same pairs as signed
    ending = "?" + "&".join(f"{key}={value}" for key, value in query.items()) if query else ""
    # Send it - Purpose: Store the thing
    send("PUT", f"http://127.0.0.1:10000/devstoreaccount1/{path}{ending}", body, headers)


# Name a dummy Amazon proof - Purpose: The look-alike reads the dummy key and does not verify the signature, and unsigned overwrites are refused
AMAZON = {"Authorization": "AWS4-HMAC-SHA256 Credential=dummy/20260101/us-east-1/s3/aws4_request, SignedHeaders=host, Signature=0"}
# Create the Amazon bucket - Purpose: Dummy identity
send("PUT", f"http://127.0.0.1:5001/{NAME}", headers=AMAZON)
# Create the Google bucket - Purpose: JSON interface
send("POST", "http://127.0.0.1:4443/storage/v1/b", json.dumps({"name": NAME}).encode(), {"Content-Type": "application/json"})
# Create the Azure container - Purpose: Signed request
azure(NAME, {"restype": "container"}, b"", {})
# Store every object on all three - Purpose: Same bytes everywhere
for key, data in OBJECTS.items():
    # Store on Amazon - Purpose: Plain upload
    send("PUT", f"http://127.0.0.1:5001/{NAME}/{key}", data, {**AMAZON, "Content-Type": "application/octet-stream"})
    # Store on Google - Purpose: JSON upload interface
    send("POST", f"http://127.0.0.1:4443/upload/storage/v1/b/{NAME}/o?uploadType=media&name={key.replace('/', '%2F')}", data, {"Content-Type": "application/octet-stream"})
    # Store on Azure - Purpose: Signed block blob
    azure(f"{NAME}/{key}", {}, data, {"x-ms-blob-type": "BlockBlob"})
