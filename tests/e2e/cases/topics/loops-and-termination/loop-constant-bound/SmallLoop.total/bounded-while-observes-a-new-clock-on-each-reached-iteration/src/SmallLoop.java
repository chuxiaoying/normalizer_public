import normalizer.intrinsics.N;
class SmallLoop {
    static long total(long value) {
        long answer = value;
        int i = 0;
        while (i < 3) {
            answer += N.currentTimeMillis();
            i += 2;
        }
        return answer;
    }
}
