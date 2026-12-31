package vampire.game;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.SocketTimeoutException;
import java.net.URL;
import java.net.UnknownHostException;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ConcurrentLinkedDeque;
import javax.net.ssl.SSLException;
import javax.net.ssl.SSLParameters;
import javax.net.ssl.SSLSocket;
import javax.net.ssl.SSLSocketFactory;

/** Internet para los juegos: los pedidos a sitios y las conexiones cifradas. */
public final class Red {
    private static String text(byte[] b) {
        return new String(b, StandardCharsets.UTF_8);
    }

    private static byte[] bytes(String s) {
        return s.getBytes(StandardCharsets.UTF_8);
    }

    /** Entrega el número de respuesta, los encabezados y el contenido; o -1 y por qué. */
    public static byte[][] ask(byte[] method, byte[] url, byte[] headers, byte[] body, int ms) {
        String why;
        HttpURLConnection c = null;
        try {
            c = (HttpURLConnection) new URL(text(url)).openConnection();
            c.setConnectTimeout(ms);
            c.setReadTimeout(ms);
            c.setRequestMethod(text(method));
            for (String line : text(headers).split("\r\n")) {
                int at = line.indexOf(':');
                if (at > 0) c.setRequestProperty(line.substring(0, at), line.substring(at + 1).trim());
            }
            if (body.length > 0) {
                c.setDoOutput(true);
                c.setFixedLengthStreamingMode(body.length);
                c.getOutputStream().write(body);
            }
            int status = c.getResponseCode();
            StringBuilder heads = new StringBuilder();
            for (Map.Entry<String, List<String>> e : c.getHeaderFields().entrySet())
                if (e.getKey() != null)
                    for (String v : e.getValue()) heads.append(e.getKey()).append(": ").append(v).append("\r\n");
            ByteArrayOutputStream all = new ByteArrayOutputStream();
            InputStream in = status < 400 ? c.getInputStream() : c.getErrorStream();
            byte[] part = new byte[65536];
            for (int n; in != null && (n = in.read(part)) > 0; ) {
                all.write(part, 0, n);
                if (all.size() > 512 << 20) throw new IOException("la respuesta es demasiado grande");
            }
            return new byte[][] {bytes("" + status), bytes(heads.toString()), all.toByteArray()};
        } catch (SocketTimeoutException e) {
            why = "tardó demasiado";
        } catch (UnknownHostException e) {
            why = "no se encontró ese sitio";
        } catch (SSLException e) {
            why = "su certificado no es de confianza";
        } catch (Exception e) {
            why = "el sitio no respondió";
        } finally {
            if (c != null) c.disconnect();
        }
        return new byte[][] {bytes("-1"), new byte[0], bytes(why)};
    }

    private static final class Cable extends Thread {
        SSLSocket socket;
        final ConcurrentLinkedDeque<byte[]> arrived = new ConcurrentLinkedDeque<>();
        volatile boolean ended;

        @Override
        public void run() {
            try {
                InputStream in = socket.getInputStream();
                byte[] part = new byte[16384];
                for (int n; (n = in.read(part)) > 0; ) arrived.add(Arrays.copyOf(part, n));
            } catch (IOException e) {
                // Se cortó: el juego se entera por `receive`.
            }
            ended = true;
        }
    }

    public static Object open(byte[] host, int port) throws IOException {
        SSLSocket s = (SSLSocket) SSLSocketFactory.getDefault().createSocket(text(host), port);
        SSLParameters p = s.getSSLParameters();
        p.setEndpointIdentificationAlgorithm("HTTPS");
        s.setSSLParameters(p);
        s.setSoTimeout(10000);
        s.startHandshake();
        s.setSoTimeout(0);
        s.setTcpNoDelay(true);
        Cable c = new Cable();
        c.socket = s;
        c.setDaemon(true);
        c.start();
        return c;
    }

    public static boolean send(Object cable, byte[] data) {
        try {
            ((Cable) cable).socket.getOutputStream().write(data);
            return true;
        } catch (IOException e) {
            return false;
        }
    }

    /** Lo que llegó, vacío si nada todavía, o nulo si se cerró. */
    public static byte[] receive(Object cable, int most) {
        Cable c = (Cable) cable;
        boolean ended = c.ended;
        byte[] b = c.arrived.poll();
        if (b == null) return ended ? null : new byte[0];
        if (b.length <= most) return b;
        c.arrived.addFirst(Arrays.copyOfRange(b, most, b.length));
        return Arrays.copyOf(b, most);
    }

    public static void shut(Object cable) {
        try {
            ((Cable) cable).socket.close();
        } catch (IOException e) {
            // Ya estaba cerrada.
        }
    }
}
