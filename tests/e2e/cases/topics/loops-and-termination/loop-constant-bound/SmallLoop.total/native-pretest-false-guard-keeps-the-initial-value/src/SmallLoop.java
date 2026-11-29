class SmallLoop {
    static long total(long value) {
        long answer = value;
        int i = 9;
        while (i < 8) {
            answer += i;
            i += 3;
        }
        return answer + i;
    }
}
