class Res {
    public native void close();
}

class ResourceDemo {
    static int run(int x) {
        {
            Res resource = new Res();
            try {
                return x;
            } finally {
                resource.close();
            }
        }
    }
}
