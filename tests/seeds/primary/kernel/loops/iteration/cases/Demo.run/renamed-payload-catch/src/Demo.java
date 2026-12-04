class PortError extends RuntimeException { int data; }

class Demo {
    static int run(int x) {
        try {
            return x;
        } catch (PortError e) {
            return 0;
        }
    }
}
