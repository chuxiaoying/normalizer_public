class SmallLoop {
    static long total(long value, boolean moves) {
        long answer = value;
        int i = 1;
        while (i < 8) {
            answer += i;
            if (moves) i += 3;
        }
        return answer + i;
    }
}
