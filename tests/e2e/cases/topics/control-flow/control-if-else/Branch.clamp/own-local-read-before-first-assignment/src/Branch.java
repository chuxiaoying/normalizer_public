class Branch {
    static int clamp(boolean low, int left, int right) {
        final int selected;
        if (low) {
            selected = selected + left;
        } else {
            selected = right;
        }
        return selected;
    }
}
