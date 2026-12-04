import normalizer.intrinsics.N;

class Guard {
    static boolean allowed(int cut) {
        boolean local = true;
        local |= N.currentTimeMillis() > cut;
        return local;
    }
}
