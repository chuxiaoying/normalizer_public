class Holder {
    static {
        int base = 2;
        int limit = base + 1;
        if (limit > 2) throw new IllegalStateException();
    }

    static int read() {
        return 0;
    }
}

class Calculator {
    static int summarize() {
        try {
            return Holder.read();
        } catch (ExceptionInInitializerError firstFailure) {
            return 7;
        }
    }
}
