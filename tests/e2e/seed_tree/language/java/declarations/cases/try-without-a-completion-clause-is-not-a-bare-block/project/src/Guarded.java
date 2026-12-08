class Guarded {
    static int unused(int value) {
        try {
            if (value < 0) throw new IllegalArgumentException();
            return value;
        }
    }
    static int read(int value) { return value; }
}
