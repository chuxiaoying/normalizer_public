class Guarded {
    static int read(int value) {
        try {
            if (value < 0) throw new IllegalArgumentException();
            return value;
        }
    }
}
