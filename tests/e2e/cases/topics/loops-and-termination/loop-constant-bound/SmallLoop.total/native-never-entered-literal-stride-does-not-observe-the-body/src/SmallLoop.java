import normalizer.intrinsics.N;
class SmallLoop {
    static long total(long value) {
        long answer = value;
        for (int i = 9; i < 8; i += 3) answer += N.currentTimeMillis();
        return answer;
    }
}
