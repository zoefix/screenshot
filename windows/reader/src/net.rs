//! RTen runs the models. It is a part of this program, so that nothing but the models has to come along.

use std::fs;
use std::path::Path;
use std::sync::Arc;

use rten::{Model, ModelOptions, RunOptions, ThreadPool};
use rten_tensor::prelude::*;
use rten_tensor::{NdTensor, Tensor};

use crate::trouble::Trouble;

/// Of a file with a model, in bytes. Those in use are a tenth of that.
const LARGEST: u64 = 256 << 20;

/// A model that makes numbers out of other numbers. All of these have one input and one output.
pub struct Net {
    model: Arc<Model>,
    /// None stands for the ones of the runtime, one for each core.
    threads: Option<Arc<ThreadPool>>,
}

impl Net {
    pub fn open(file: &Path) -> Result<Self, Trouble> {
        let step = file.file_name().unwrap_or_default().to_string_lossy();
        let size = fs::metadata(file).map_err(Trouble::during(&step))?.len();
        if size > LARGEST {
            return Err(Trouble::Failed(format!("{step}: too large for a model")));
        }
        // Takes longer to start, and is faster afterwards.
        let model = ModelOptions::with_all_ops().prepack_weights(true).load_file(file);
        Ok(Self { model: Arc::new(model.map_err(Trouble::during(&step))?), threads: None })
    }

    /// The same model once more, for a thread that does all of the work alone.
    pub fn alone(&self) -> Self {
        Self { model: Arc::clone(&self.model), threads: Some(Arc::new(ThreadPool::with_num_threads(1))) }
    }

    /// What the model makes of these numbers, and how many there are in each direction.
    pub fn run(&self, shape: [usize; 4], input: Vec<f32>) -> Result<(Vec<usize>, Vec<f32>), Trouble> {
        let step = "running a model";
        let input = NdTensor::<f32, 4>::try_from_data(shape, input).map_err(Trouble::during(step))?;
        let options = RunOptions::default().with_thread_pool(self.threads.clone());
        let output = self.model.run_one(input.into(), Some(options)).map_err(Trouble::during(step))?;
        let output = Tensor::<f32>::try_from(output).map_err(Trouble::during(step))?;
        let shape = output.shape().to_vec();
        Ok((shape, output.into_data()))
    }
}
