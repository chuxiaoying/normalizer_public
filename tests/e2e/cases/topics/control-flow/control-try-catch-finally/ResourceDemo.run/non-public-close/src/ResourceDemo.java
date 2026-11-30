class Res implements AutoCloseable {
    void close() { }
}

class ResourceDemo {
    static int run(int x) {
        try (Res resource = new Res()) {
            return x;
        }
    }
}
