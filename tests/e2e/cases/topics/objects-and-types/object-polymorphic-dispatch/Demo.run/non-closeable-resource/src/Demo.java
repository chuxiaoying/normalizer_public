class Res { int v; }

class Demo {
    static int run(int x) {
        try (Res r = new Res()) {
            return 1;
        }
    }
}
