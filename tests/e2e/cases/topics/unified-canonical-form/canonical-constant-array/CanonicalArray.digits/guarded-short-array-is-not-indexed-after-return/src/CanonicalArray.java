class CanonicalArray {
    static int digits(boolean compact) {
        int[] compactView = {5};
        int[] fullView = {5, 9};
        int[] selected = compact ? compactView : fullView;
        if (compact) return selected.length;
        return selected[1];
    }
}
