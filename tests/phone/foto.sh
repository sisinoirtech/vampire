#!/bin/sh
# Deja la pantalla en el registro, chica y en texto.
python3 -m venv foto > /dev/null && foto/bin/pip -q install pillow && foto/bin/python - <<'FIN'
import base64, io
from PIL import Image
i = Image.open("pantalla.png").convert("RGB")
i.thumbnail((420, 420))
b = io.BytesIO()
i.save(b, "JPEG", quality=60)
print("FOTO " + base64.b64encode(b.getvalue()).decode())
FIN
