class Res implements AutoCloseable {
    public native void close();
}

class ResourceDemo {
    static int run(int x) {
        try (Res resource = new Res()) {
            return x;
        }
    }
}
