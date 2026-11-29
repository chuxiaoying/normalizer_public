class Entry {
    static String read(Object value, boolean accept) {
        if (value instanceof String text) {
            if (accept) {
                {
                    try {
                        return text;
                    } finally {
                        text = "cleanup";
                    }
                }
            } else {
                throw new IllegalArgumentException("stop");
            }
        }
        throw new IllegalArgumentException("invalid");
    }
}
