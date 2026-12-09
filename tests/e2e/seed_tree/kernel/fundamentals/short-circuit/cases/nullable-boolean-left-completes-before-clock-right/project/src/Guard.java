import normalizer.intrinsics.N;

class Guard {
    static boolean allowed(boolean supplied, boolean approved) {
        Boolean flag = supplied ? approved : null;
        return flag && N.currentTimeMillis() > 0;
    }
}
