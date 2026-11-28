import normalizer.intrinsics.N;

class Guard {
    static boolean allowed(boolean flag, int cut) {
        return failMaybe(flag) & (N.currentTimeMillis() > cut);
    }

    static boolean failMaybe(boolean flag) {
        if (flag) throw new IllegalArgumentException("left");
        return false;
    }
}
