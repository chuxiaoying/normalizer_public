class SmallLoop {
    static long total(long value) {
        long i = 0;
        long answer = value;
        for (i = 2L; i <= 8L; i += 3L) answer += i;
        return answer + i;
    }
}
