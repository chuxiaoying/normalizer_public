import normalizer.intrinsics.N;

class Guard {
    private static boolean isApproved(@N.Nullable Boolean flag) {
        return flag != null && flag;
    }
    static boolean allowed(boolean supplied, boolean approved) {
        if (!supplied) return isApproved(null);
        return isApproved(approved);
    }
}
