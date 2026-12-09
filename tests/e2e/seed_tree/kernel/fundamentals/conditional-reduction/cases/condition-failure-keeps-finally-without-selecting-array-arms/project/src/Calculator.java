import normalizer.intrinsics.N;

class Calculator {
    static boolean decide() { throw new IllegalArgumentException(); }
    static int[] arm() { N.currentTimeMillis(); return new int[]{1}; }
    static int summarize() { return selected()[0]; }
    static int[] selected() {
        try {
            return decide() ? arm() : arm();
        } finally {
            N.currentTimeMillis();
        }
    }
}
