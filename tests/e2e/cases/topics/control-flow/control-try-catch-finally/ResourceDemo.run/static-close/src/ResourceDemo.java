class Res implements AutoCloseable {
    public static void close() { }
}

class ResourceDemo {
    static int run(int x) {
        try (Res resource = new Res()) {
            return x;
        }
    }
}
