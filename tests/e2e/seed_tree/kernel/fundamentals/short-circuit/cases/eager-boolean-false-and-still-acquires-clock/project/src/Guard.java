import normalizer.intrinsics.N;

class Guard {
    static boolean allowed(int cut) {
        return false & (N.currentTimeMillis() > cut);
    }
}
