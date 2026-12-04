class Entry {
    static String read(Object value, boolean stop) {
        String prefix = "initial:";
        if (!(value instanceof String text)) {
            {
                throw new IllegalArgumentException("guard");
            }
        } else {
            if (stop) {
                throw new IllegalArgumentException("stop");
            } else {
                prefix = "seen:";
            }
        }
        return prefix + text;
    }
}
