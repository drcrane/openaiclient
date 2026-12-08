#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>
#include <sys/types.h>
#include <sys/wait.h>
#include <termios.h>
#include <errno.h>

/*
gcc -Wall -Wextra -std=c11 -o loop_runner loop_runner.c
*/

static int get_answer(char *answer, const struct termios *normal) {
	struct termios raw;
	char ch;
	ssize_t n;

	raw = *normal;

	// Disable canonical mode and character echo
	raw.c_lflag &= ~(ICANON | ECHO);

	// Read one character at a time
	raw.c_cc[VMIN] = 1;
	raw.c_cc[VTIME] = 0;

	if (tcsetattr(STDIN_FILENO, TCSANOW, &raw) < 0) {
		perror("tcsetattr raw");
		return -1;
	}

	for (;;) {
		n = read(STDIN_FILENO, &ch, 1);

		if (n < 0 && errno == EINTR)
			continue;

		if (n != 1) {
			perror("read");
			tcsetattr(STDIN_FILENO, TCSANOW, normal);
			return -1;
		}

		if (ch == 'Y' || ch == 'y' || ch == 'N' || ch == 'n') {
			break;
		}

		printf("\nPlease press Y or N: ");
		fflush(stdout);
	}

	// ALWAYS restore normal terminal settings
	if (tcsetattr(STDIN_FILENO, TCSANOW, normal) < 0) {
		perror("tcsetattr restore");
		return -1;
	}

	*answer = ch;

	printf("%c\n", ch);

	return 0;
}

int main(int argc, char *argv[]) {
	int status;
	int exit_code;
	pid_t pid;
	char answer;
	char *exec_argv[4];
	char **exec_args = &argv[1];

	struct termios normal;

	if (argc < 2) {
		fprintf(stderr, "Usage: %s programme [arguments...]\n", argv[0]);
		return 1;
	}

	if (!isatty(STDIN_FILENO)) {
		fprintf(stderr, "Standard input is not a terminal.\n");
		return 1;
	}

	// Save original terminal settings
	if (tcgetattr(STDIN_FILENO, &normal) < 0) {
		perror("tcgetattr");
		return 1;
	}

	do {
		// Make sure terminal is in normal mode
		if (tcsetattr(STDIN_FILENO, TCSANOW, &normal) < 0) {
			perror("tcsetattr");
			return 1;
		}

		// Create child process
		pid = fork();

		if (pid < 0) {
			perror("fork");
			return 1;
		}

		if (pid == 0) {
			// Child: execute external programme
			execvp(exec_args[0], exec_args);

			perror("execvp");
			_exit(127);
		}

		do {
			pid_t result = waitpid(pid, &status, 0);

			if (result >= 0)
				break;

			if (errno != EINTR)
			{
				perror("waitpid");
				return 1;
			}

		} while (1);

		if (tcsetattr(STDIN_FILENO, TCSANOW, &normal) < 0) {
			perror("tcsetattr");
			return 1;
		}

		if (WIFEXITED(status)) {
			exit_code = WEXITSTATUS(status);
		} else if (WIFSIGNALED(status)) {
			printf("\nProgramme terminated by signal %d\n", WTERMSIG(status));
			break;
		} else {
			printf("\nProgramme terminated unexpectedly.\n");
			break;
		}

		printf("\nProgramme returned status code: %d\n",
			   exit_code);

		// Alter the arguments for the next execution
		if (exit_code == 1) {
			exec_argv[0] = argv[1];
			exec_argv[1] = (argc > 2) ? argv[2] : NULL;
			exec_argv[2] = NULL;
			exec_args = exec_argv;
		} else if (exit_code == 2) {
			exec_argv[0] = argv[1];
			if (argc > 2) {
				exec_argv[1] = argv[2];
				exec_argv[2] = "--role=tool";
				exec_argv[3] = NULL;
			} else {
				exec_argv[1] = "--role=tool";
				exec_argv[2] = NULL;
			}
			exec_args = exec_argv;
		}

		// Ask whether to execute again
		if (exit_code > 0 && exit_code < 32) {
			printf("Execute again? (Y/N): ");
			fflush(stdout);

			if (get_answer(&answer, &normal) < 0) {
				break;
			}
		} else {
			printf("No further execution required.\n");
			break;
		}

	} while (answer == 'Y' || answer == 'y');

	// Final terminal restoration
	tcsetattr(STDIN_FILENO, TCSANOW, &normal);

	printf("\nRunner terminated.\n");

	return 0;
}


