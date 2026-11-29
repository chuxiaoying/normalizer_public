class SmallLoop {
    static long total(long value) {
        long answer = value;
        long limit = 99L;
        for (long i = 0L; i < limit; i++) {
            {
                if (i == 3L) break;
                answer += i;
            }
        }
        return answer;
    }
}
