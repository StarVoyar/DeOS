use core::array;
use core::future::Future;
use core::hint::spin_loop;
use core::pin::Pin;
use core::task::{Context, Waker};

type Task<'a> = Pin<&'a mut (dyn Future<Output = ()> + 'a)>;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TaskCapacityExceeded;

pub struct Executor<'a, const TASKS: usize> {
    tasks: [Option<Task<'a>>; TASKS],
    cursor: usize,
}

impl<'a, const TASKS: usize> Executor<'a, TASKS> {
    pub fn new() -> Self {
        Self {
            tasks: array::from_fn(|_| None),
            cursor: 0,
        }
    }

    pub fn spawn<F>(&mut self, task: Pin<&'a mut F>) -> Result<(), TaskCapacityExceeded>
    where
        F: Future<Output = ()> + 'a,
    {
        let slot = self
            .tasks
            .iter_mut()
            .find(|slot| slot.is_none())
            .ok_or(TaskCapacityExceeded)?;
        let task: Task<'a> = task;
        *slot = Some(task);
        Ok(())
    }

    pub fn poll_tasks(&mut self) -> usize {
        if TASKS == 0 {
            return 0;
        }

        let mut context = Context::from_waker(Waker::noop());
        let mut pending = 0;

        for offset in 0..TASKS {
            let index = (self.cursor + offset) % TASKS;
            let is_pending = match self.tasks[index].as_mut() {
                Some(task) => task.as_mut().poll(&mut context).is_pending(),
                None => continue,
            };
            if is_pending {
                pending += 1;
            } else {
                self.tasks[index] = None;
            }
        }

        self.cursor = (self.cursor + 1) % TASKS;
        pending
    }

    pub fn run(&mut self) -> ! {
        loop {
            self.poll_tasks();
            spin_loop();
        }
    }
}

impl<const TASKS: usize> Default for Executor<'_, TASKS> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::Executor;
    use core::future::{pending, ready};
    use core::pin::Pin;

    #[test]
    fn retires_completed_tasks_and_keeps_pending_tasks() {
        let mut completed = ready(());
        let mut waiting = pending::<()>();
        let mut executor = Executor::<2>::new();
        executor.spawn(Pin::new(&mut completed)).unwrap();
        executor.spawn(Pin::new(&mut waiting)).unwrap();

        assert_eq!(executor.poll_tasks(), 1);
        assert_eq!(executor.poll_tasks(), 1);
    }

    #[test]
    fn reports_task_capacity_exhaustion() {
        let mut first = pending::<()>();
        let mut second = pending::<()>();
        let mut executor = Executor::<1>::new();
        executor.spawn(Pin::new(&mut first)).unwrap();
        assert!(executor.spawn(Pin::new(&mut second)).is_err());
    }
}
