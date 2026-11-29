class SmallLoop {
    static long total(long value) {
        long answer = value;
        for (int i = 9; i >= 2; i += -2) answer += i;
        return answer;
    }
}
