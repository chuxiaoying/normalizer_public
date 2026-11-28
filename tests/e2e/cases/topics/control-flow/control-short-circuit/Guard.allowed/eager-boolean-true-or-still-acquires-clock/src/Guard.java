import normalizer.intrinsics.N;

class Guard {
    static boolean allowed(int cut) {
        return true | (N.currentTimeMillis() > cut);
    }
}
