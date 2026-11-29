class Entry {
    private static String classify(Object input) {
        if (input == null) return "missing";
        if (input instanceof String) return "manual label";
        return "measured value";
    }
    static String read(boolean supplied, boolean measured) {
        if (!supplied) return classify(null);
        if (measured) return classify(2.5);
        return classify("manual");
    }
}
