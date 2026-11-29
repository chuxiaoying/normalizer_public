class Entry {
    static String read(boolean ready, boolean keep) {
        Object label = ready ? "available" : null;
        if (!(label instanceof String text) || !keep) {
            return "";
        }
        return text;
    }
}
