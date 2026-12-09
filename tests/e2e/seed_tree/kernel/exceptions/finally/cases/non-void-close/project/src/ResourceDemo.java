interface Closing { void close(); }

class Res implements Closing {
    public int close() { return 0; }
}

class ResourceDemo {
    static int run(int x) {
        Res resource = new Res();
        try { return x; } finally { resource.close(); }
    }
}
