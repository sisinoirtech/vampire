package vampire.game;

import org.libsdl.app.SDLActivity;

/** La pantalla del juego. */
public class Juego extends SDLActivity {
    @Override
    protected void onDestroy() {
        super.onDestroy();
        // La próxima vez empieza de cero, como cualquier programa.
        System.exit(0);
    }
}
