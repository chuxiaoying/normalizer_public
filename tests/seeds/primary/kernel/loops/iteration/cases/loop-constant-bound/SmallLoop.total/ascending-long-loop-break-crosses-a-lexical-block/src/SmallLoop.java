class SmallLoop {
    static long total(long value) {
        long answer = value;
        for (long i = 5L; i <= 13L; i += 2L) {
            {
                if (i == 9L) break;
                answer += i;
            }
        }
        return answer;
    }
}
