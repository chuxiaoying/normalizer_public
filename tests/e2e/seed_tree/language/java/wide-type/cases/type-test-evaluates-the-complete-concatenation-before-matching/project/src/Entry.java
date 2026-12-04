class Entry {
    static String read(boolean rejected) {
        int divisor = rejected ? 0 : 4;
        try {
            if ("batch-" + (64 / divisor) instanceof String) return "label ready";
            return "no label";
        } catch (ArithmeticException failure) {
            return "invalid batch";
        }
    }
}
