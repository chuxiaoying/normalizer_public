class Guard {
    static boolean allowed(boolean keepLabel) {
        String caption = "ready";
        if (!keepLabel) caption = null;
        return caption != null;
    }
}
