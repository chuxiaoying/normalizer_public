import normalizer.intrinsics.N;

class Matrix {
    static int depth() {
        N.currentTimeMillis();
        return 2;
    }

    static int size() {
        return new int[2][-1][depth()].length;
    }
}
