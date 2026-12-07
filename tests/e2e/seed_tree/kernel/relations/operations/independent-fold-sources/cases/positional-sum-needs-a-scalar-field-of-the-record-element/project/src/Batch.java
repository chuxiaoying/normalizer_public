import normalizer.intrinsics.N;
class Line { int amount; }
class Batch {
    static int firstId(Line[] lines) {
        int total;
        /* @normalizer-ir total = sum from [0,N.length(lines)) as i yield lines[i] */
        return total;
    }
}
