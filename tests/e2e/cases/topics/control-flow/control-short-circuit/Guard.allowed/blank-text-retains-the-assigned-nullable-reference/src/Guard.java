import normalizer.intrinsics.N;

class Guard {
    static boolean allowed(boolean supplied, @N.Nullable String label) {
        String selected;
        if (supplied) selected = label;
        else selected = null;
        return selected != null;
    }
}
