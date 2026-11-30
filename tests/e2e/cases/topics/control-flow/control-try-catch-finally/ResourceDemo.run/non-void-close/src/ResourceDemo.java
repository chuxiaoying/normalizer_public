class Res implements AutoCloseable {
    public int close() { return 0; }
}

class ResourceDemo {
    static int run(int x) {
        try (Res resource = new Res()) {
            return x;
        }
    }
}
