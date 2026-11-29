class SmallLoop {
    static long total(long value) {
        long answer = value;
        int i = 9;
        while ((long) i < 8L) {
            answer += i;
            i += 3;
        }
        return answer + i;
    }
}
