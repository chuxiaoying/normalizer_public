import normalizer.intrinsics.N;
class SmallLoop {
    static long total(long value) {
        long answer = value;
        int i = 9;
        do {
            answer += N.currentTimeMillis();
            i += 2;
        } while (i < 3);
        return answer;
    }
}
